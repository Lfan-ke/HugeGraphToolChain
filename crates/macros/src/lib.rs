// Licensed to the Apache Software Foundation (ASF) under one
// or more contributor license agreements.  See the NOTICE file
// distributed with this work for additional information
// regarding copyright ownership.  The ASF licenses this file
// to you under the Apache License, Version 2.0 (the
// "License"); you may not use this file except in compliance
// with the License.  You may obtain a copy of the License at
//
//   http://www.apache.org/licenses/LICENSE-2.0
//
// Unless required by applicable law or agreed to in writing,
// software distributed under the License is distributed on an
// "AS IS" BASIS, WITHOUT WARRANTIES OR CONDITIONS OF ANY
// KIND, either express or implied.  See the License for the
// specific language governing permissions and limitations
// under the License.

use proc_macro::TokenStream;
use quote::quote;
use syn::{Data, DeriveInput, Expr, Lit, Meta, parse_macro_input};

fn extract_label(input: &DeriveInput, default_name: &str) -> String {
    for attr in &input.attrs {
        if attr.path().is_ident("hugegraph")
            && let Meta::NameValue(nv) = &attr.meta
            && let Expr::Lit(expr_lit) = &nv.value
            && let Lit::Str(lit_str) = &expr_lit.lit
        {
            return lit_str.value();
        }
    }
    default_name.to_ascii_lowercase()
}

#[proc_macro_derive(GraphVertex, attributes(hugegraph))]
pub fn derive_graph_vertex(input: TokenStream) -> TokenStream {
    let input = parse_macro_input!(input as DeriveInput);
    let name = &input.ident;
    let label = extract_label(&input, &name.to_string());

    let Data::Struct(data) = &input.data else {
        return syn::Error::new_spanned(name, "GraphVertex only supports structs")
            .to_compile_error()
            .into();
    };

    let mut id_expr = quote!(None);
    let mut prop_inserts = Vec::new();

    for field in &data.fields {
        let Some(ident) = &field.ident else {
            continue;
        };
        let key = ident.to_string();
        if key == "id" {
            id_expr = quote!(Some(::hugegraph_model::VertexId::from(self.#ident.clone())));
        } else {
            prop_inserts.push(quote! {
                properties.insert(
                    #key.to_owned(),
                    ::serde_json::to_value(&self.#ident).unwrap_or(::serde_json::Value::Null),
                );
            });
        }
    }

    let expanded = quote! {
        impl #name {
            pub fn into_new_vertex(&self) -> ::hugegraph_model::NewVertex {
                let mut properties = ::std::collections::BTreeMap::new();
                #(#prop_inserts)*
                ::hugegraph_model::NewVertex {
                    id: #id_expr,
                    label: #label.to_owned(),
                    properties,
                }
            }
        }
    };

    TokenStream::from(expanded)
}

#[proc_macro_derive(GraphEdge, attributes(hugegraph))]
pub fn derive_graph_edge(input: TokenStream) -> TokenStream {
    let input = parse_macro_input!(input as DeriveInput);
    let name = &input.ident;
    let label = extract_label(&input, &name.to_string());

    let Data::Struct(data) = &input.data else {
        return syn::Error::new_spanned(name, "GraphEdge only supports structs")
            .to_compile_error()
            .into();
    };

    let mut has_out_v = false;
    let mut has_in_v = false;
    let mut prop_inserts = Vec::new();

    for field in &data.fields {
        let Some(ident) = &field.ident else {
            continue;
        };
        let key = ident.to_string();
        match key.as_str() {
            "out_v" => has_out_v = true,
            "in_v" => has_in_v = true,
            "out_v_label" | "in_v_label" => {}
            _ => {
                prop_inserts.push(quote! {
                    properties.insert(
                        #key.to_owned(),
                        ::serde_json::to_value(&self.#ident).unwrap_or(::serde_json::Value::Null),
                    );
                });
            }
        }
    }

    if !has_out_v || !has_in_v {
        return syn::Error::new_spanned(
            name,
            "GraphEdge struct must define `out_v` and `in_v` fields",
        )
        .to_compile_error()
        .into();
    }

    let expanded = quote! {
        impl #name {
            pub fn into_new_edge(
                &self,
                out_v_label: &str,
                in_v_label: &str,
            ) -> ::hugegraph_model::NewEdge {
                let mut properties = ::std::collections::BTreeMap::new();
                #(#prop_inserts)*
                ::hugegraph_model::NewEdge {
                    label: #label.to_owned(),
                    out_v: ::hugegraph_model::VertexId::from(self.out_v.clone()),
                    in_v: ::hugegraph_model::VertexId::from(self.in_v.clone()),
                    out_v_label: out_v_label.to_owned(),
                    in_v_label: in_v_label.to_owned(),
                    properties,
                }
            }
        }
    };

    TokenStream::from(expanded)
}
