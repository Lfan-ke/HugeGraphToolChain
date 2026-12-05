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
// Unless required by applicable law or agreed to in writing, software
// distributed under the License is distributed on an "AS IS" BASIS,
// WITHOUT WARRANTIES OR CONDITIONS OF ANY KIND, either express or implied.
// See the License for the specific language governing permissions and
// limitations under the License.

use std::collections::BTreeMap;

use hugegraph_client::{AuthConfig, Client, PropertyAction};
use hugegraph_common::SecretString;
use hugegraph_model::{
    AggregateType, Cardinality, DataType, EdgeLabel, Frequency, GraphMode, IdStrategySpec, NewEdge,
    NewVertex, PropertyKey, VertexLabel, WriteType,
};
use serde_json::json;

fn url() -> Option<String> {
    let url = std::env::var("HUGEGRAPH_URL")
        .ok()
        .filter(|text| !text.is_empty());
    if url.is_none() {
        static ONCE: std::sync::Once = std::sync::Once::new();
        ONCE.call_once(|| {
            eprintln!("HUGEGRAPH_URL not set, skipping upstream_port");
        });
    }
    url
}

async fn client() -> Option<Client> {
    let base = url()?;
    let graph = std::env::var("HUGEGRAPH_GRAPH").unwrap_or_else(|_| "hugegraph".to_owned());
    let mut builder = Client::builder(base).graph(graph);
    if let Ok(user) = std::env::var("HUGEGRAPH_USER") {
        let password = std::env::var("HUGEGRAPH_PASSWORD").unwrap_or_default();
        builder = builder.auth(AuthConfig::Basic {
            username: user,
            password: SecretString::new(password),
        });
    }
    Some(builder.connect().await.expect("connect"))
}

fn unique(test: &str) -> String {
    format!("port_{test}_{}", std::process::id())
}

async fn create_pk(client: &Client, name: &str, data_type: DataType) {
    let pk = PropertyKey {
        name: name.to_owned(),
        data_type,
        cardinality: Cardinality::Single,
        aggregate_type: AggregateType::None,
        write_type: WriteType::Oltp,
        user_data: BTreeMap::new(),
    };
    client
        .schema()
        .create_property_key(&pk)
        .await
        .expect("property key");
}

async fn create_vl(client: &Client, name: &str, keys: &[&str]) {
    let vl = VertexLabel {
        name: name.to_owned(),
        id_strategy: IdStrategySpec::PrimaryKey {
            primary_keys: vec![keys[0].to_owned()],
        },
        properties: keys.iter().map(|s| (*s).to_owned()).collect(),
        nullable_keys: keys.iter().skip(1).map(|s| (*s).to_owned()).collect(),
        ttl: 0,
        ttl_start_time: None,
        enable_label_index: true,
        user_data: BTreeMap::new(),
    };
    client
        .schema()
        .create_vertex_label(&vl)
        .await
        .expect("vertex label");
}

async fn create_el(client: &Client, name: &str, source: &str, target: &str) {
    let el = EdgeLabel {
        name: name.to_owned(),
        source_label: source.to_owned(),
        target_label: target.to_owned(),
        frequency: Frequency::Single,
        properties: Vec::new(),
        sort_keys: Vec::new(),
        nullable_keys: Vec::new(),
        ttl: 0,
        ttl_start_time: None,
        enable_label_index: true,
        user_data: BTreeMap::new(),
    };
    client
        .schema()
        .create_edge_label(&el)
        .await
        .expect("edge label");
}

#[tokio::test]
async fn add_and_eliminate_vertex_property() {
    let Some(client) = client().await else { return };
    let label = unique("vprop");
    let k_name = format!("{label}_name");
    let k_age = format!("{label}_age");
    create_pk(&client, &k_name, DataType::Text).await;
    create_pk(&client, &k_age, DataType::Int).await;
    create_vl(&client, &label, &[&k_name, &k_age]).await;

    let created = client
        .graph()
        .create_vertex(&NewVertex {
            id: None,
            label: label.clone(),
            properties: BTreeMap::from([(k_name.clone(), json!("marko"))]),
        })
        .await
        .expect("create vertex");

    let updated = client
        .graph()
        .update_vertex_properties(
            &created.id,
            &label,
            BTreeMap::from([(k_age.clone(), json!(29))]),
            PropertyAction::Append,
        )
        .await
        .expect("append property");
    assert_eq!(updated.properties.get(&k_age), Some(&json!(29)));

    let eliminated = client
        .graph()
        .update_vertex_properties(
            &created.id,
            &label,
            BTreeMap::from([(k_age.clone(), json!(29))]),
            PropertyAction::Eliminate,
        )
        .await
        .expect("eliminate property");
    assert!(!eliminated.properties.contains_key(&k_age));

    client
        .schema()
        .delete_vertex_label(&label)
        .await
        .expect("cleanup vl");
}

#[tokio::test]
async fn batch_insert_vertices_and_gremlin_count() {
    let Some(client) = client().await else { return };
    let label = unique("batch");
    let k_name = format!("{label}_name");
    create_pk(&client, &k_name, DataType::Text).await;
    create_vl(&client, &label, &[&k_name]).await;

    let batch: Vec<NewVertex> = (0..20)
        .map(|i| NewVertex {
            id: None,
            label: label.clone(),
            properties: BTreeMap::from([(k_name.clone(), json!(format!("v{i}")))]),
        })
        .collect();
    let ids = client
        .graph()
        .create_vertices(&batch)
        .await
        .expect("batch create");
    assert_eq!(ids.len(), 20);

    let count = client
        .gremlin()
        .execute_raw(
            &format!("g.V().hasLabel('{label}').count()"),
            BTreeMap::new(),
        )
        .await
        .expect("count");
    assert!(matches!(
        count.data.first(),
        Some(
            hugegraph_client::gremlin::Value::Int64(20)
                | hugegraph_client::gremlin::Value::Int32(20)
        )
    ));

    client
        .schema()
        .delete_vertex_label(&label)
        .await
        .expect("cleanup vl");
}

#[tokio::test]
async fn schema_round_trip() {
    let Some(client) = client().await else { return };
    let label = unique("schema");
    let k_name = format!("{label}_name");
    let el_name = format!("{label}_knows");
    create_pk(&client, &k_name, DataType::Text).await;
    create_vl(&client, &label, &[&k_name]).await;
    create_el(&client, &el_name, &label, &label).await;

    let keys = client.schema().list_property_keys().await.expect("keys");
    assert!(keys.iter().any(|k| k.name == k_name));

    let vls = client.schema().list_vertex_labels().await.expect("vls");
    let vl = vls.iter().find(|v| v.name == label).expect("vl listed");
    assert!(matches!(vl.id_strategy, IdStrategySpec::PrimaryKey { .. }));

    let els = client.schema().list_edge_labels().await.expect("els");
    let el = els.iter().find(|e| e.name == el_name).expect("el listed");
    assert_eq!(el.source_label, label);
    assert_eq!(el.target_label, label);

    client
        .schema()
        .delete_edge_label(&el_name)
        .await
        .expect("cleanup el");
    client
        .schema()
        .delete_vertex_label(&label)
        .await
        .expect("cleanup vl");
}

#[tokio::test]
async fn graph_mode_starts_at_none() {
    let Some(client) = client().await else { return };
    let mode = client.graphs().mode().await.expect("mode");
    assert_eq!(mode, GraphMode::None);
}

#[tokio::test]
async fn kout_traverses_edges() {
    let Some(client) = client().await else { return };
    let label = unique("kout");
    let k_name = format!("{label}_name");
    let edge = format!("{label}_link");
    create_pk(&client, &k_name, DataType::Text).await;
    create_vl(&client, &label, &[&k_name]).await;
    create_el(&client, &edge, &label, &label).await;

    let mut ids = Vec::new();
    for i in 0..3 {
        let v = client
            .graph()
            .create_vertex(&NewVertex {
                id: None,
                label: label.clone(),
                properties: BTreeMap::from([(k_name.clone(), json!(format!("n{i}")))]),
            })
            .await
            .expect("vertex");
        ids.push(v.id);
    }

    for target in ids.iter().skip(1) {
        client
            .graph()
            .create_edge(&NewEdge {
                label: edge.clone(),
                out_v: ids[0].clone(),
                in_v: target.clone(),
                out_v_label: label.clone(),
                in_v_label: label.clone(),
                properties: BTreeMap::new(),
            })
            .await
            .expect("edge");
    }

    let reached = client
        .traverser()
        .kout_get(&ids[0], "BOTH", &edge, 1, true)
        .await
        .expect("kout");
    let neighbors = reached
        .get("vertices")
        .and_then(serde_json::Value::as_array)
        .expect("kout returns vertices");
    assert_eq!(neighbors.len(), 2);

    client
        .schema()
        .delete_edge_label(&edge)
        .await
        .expect("cleanup el");
    client
        .schema()
        .delete_vertex_label(&label)
        .await
        .expect("cleanup vl");
}
