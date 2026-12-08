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

use std::collections::BTreeMap;
use std::sync::Arc;

use gremlin::GremlinRequest;
use hugegraph_client::{Auth, Client, GraphSession, UserdataAction};
use hugegraph_common::ErrorKind;
use hugegraph_model::schema::IndexBaseType;
use hugegraph_model::{
    AggregateType, Cardinality, CypherRequest, DataType, EdgeLabel, Frequency, IndexLabel,
    IndexType, PropertyKey, VertexLabel, WriteType,
};
use hugegraph_transport::OutboundPolicy;
use serde_json::json;
use wiremock::matchers::{body_partial_json, method, path, query_param};
use wiremock::{Mock, MockServer, ResponseTemplate};

async fn connect_gs_client(server: &MockServer) -> Client {
    Mock::given(method("GET"))
        .and(path("/versions"))
        .respond_with(ResponseTemplate::new(200).set_body_json(json!({
            "versions": { "version": "1.7.0", "core": "1.7.0", "api": "0.70" }
        })))
        .mount(server)
        .await;

    Client::builder(server.uri())
        .graphspace("DEFAULT")
        .graph("hugegraph")
        .connect()
        .await
        .unwrap()
}

async fn run_session_queries<S: GraphSession>(session: &S) {
    let g_res = session
        .execute_gremlin(GremlinRequest::new("g.V().count()"))
        .await
        .unwrap();
    assert_eq!(g_res.data.len(), 1);

    let c_res = session
        .execute_cypher(
            CypherRequest::new("MATCH (n) WHERE n.name = $name RETURN n")
                .with_param("name", json!("alice")),
        )
        .await
        .unwrap();
    assert_eq!(c_res["results"][0]["name"], json!("alice"));
}

#[tokio::test]
async fn cypher_contract_validates_params_supports_get_and_parses_structured_errors() {
    let server = MockServer::start().await;
    let client = connect_gs_client(&server).await;

    Mock::given(method("POST"))
        .and(path("/graphspaces/DEFAULT/graphs/hugegraph/cypher"))
        .and(body_partial_json(json!({
            "cypher": "MATCH (n) WHERE n.name = $name AND n.note = '$literal' RETURN n",
            "parameters": { "name": "alice" }
        })))
        .respond_with(ResponseTemplate::new(200).set_body_json(json!({
            "results": [{ "name": "alice" }]
        })))
        .mount(&server)
        .await;

    Mock::given(method("GET"))
        .and(path("/graphspaces/DEFAULT/graphs/hugegraph/cypher"))
        .and(query_param("cypher", "MATCH (n) RETURN count(n)"))
        .respond_with(ResponseTemplate::new(200).set_body_json(json!({
            "results": [{ "count": 5 }]
        })))
        .mount(&server)
        .await;

    let ok_post = client
        .cypher()
        .execute(
            &CypherRequest::new("MATCH (n) WHERE n.name = $name AND n.note = '$literal' RETURN n")
                .with_param("name", json!("alice")),
        )
        .await
        .unwrap();
    assert_eq!(ok_post["results"][0]["name"], json!("alice"));

    let ok_get = client
        .cypher()
        .execute_get("MATCH (n) RETURN count(n)")
        .await
        .unwrap();
    assert_eq!(ok_get["results"][0]["count"], json!(5));

    // > 16 parameters rejected client-side
    let mut too_many = BTreeMap::new();
    for i in 0..17 {
        too_many.insert(format!("p{i}"), json!(i));
    }
    let err_too_many = client
        .cypher()
        .execute(&CypherRequest::new("RETURN 1").with_parameters(too_many))
        .await
        .unwrap_err();
    assert_eq!(err_too_many.kind, ErrorKind::Validation);

    // Reserved sentinel value rejected (including nested)
    let err_sentinel = client
        .cypher()
        .execute(
            &CypherRequest::new("MATCH (n) WHERE n.x = $x RETURN n")
                .with_param("x", json!({ "nested": "  cypher.null" })),
        )
        .await
        .unwrap_err();
    assert_eq!(err_sentinel.kind, ErrorKind::Validation);

    // Unbound $param rejected
    let err_unbound = client
        .cypher()
        .execute(&CypherRequest::new(
            "MATCH (n) WHERE n.id = $missing RETURN n",
        ))
        .await
        .unwrap_err();
    assert_eq!(err_unbound.kind, ErrorKind::Validation);

    // HTTP 200 with status.code = 400 and status.attributes.errors parsed into Validation
    let err_server = MockServer::start().await;
    let err_client = connect_gs_client(&err_server).await;
    Mock::given(method("POST"))
        .and(path("/graphspaces/DEFAULT/graphs/hugegraph/cypher"))
        .respond_with(ResponseTemplate::new(200).set_body_json(json!({
            "status": {
                "code": 400,
                "message": "SyntaxError",
                "attributes": {
                    "errors": [{
                        "code": "CYPHER_SYNTAX",
                        "message": "unexpected token",
                        "hint": "check RETURN clause"
                    }]
                }
            }
        })))
        .mount(&err_server)
        .await;

    let structured_err = err_client
        .cypher()
        .execute(&CypherRequest::new("INVALID"))
        .await
        .unwrap_err();
    assert_eq!(structured_err.kind, ErrorKind::Validation);
    assert!(structured_err.to_string().contains("CYPHER_SYNTAX"));
    assert!(structured_err.to_string().contains("check RETURN clause"));
}

#[tokio::test]
async fn schema_userdata_and_index_label_async_tasks_and_graph_session() {
    let server = MockServer::start().await;
    let client = connect_gs_client(&server).await;

    Mock::given(method("PUT"))
        .and(path(
            "/graphspaces/DEFAULT/graphs/hugegraph/schema/propertykeys/age",
        ))
        .and(query_param("action", "append"))
        .respond_with(ResponseTemplate::new(200).set_body_json(json!({
            "name": "age",
            "userdata": { "min": 0 }
        })))
        .mount(&server)
        .await;

    Mock::given(method("PUT"))
        .and(path(
            "/graphspaces/DEFAULT/graphs/hugegraph/schema/indexlabels/personByAge",
        ))
        .and(query_param("action", "eliminate"))
        .respond_with(ResponseTemplate::new(200).set_body_json(json!({
            "name": "personByAge"
        })))
        .mount(&server)
        .await;

    Mock::given(method("POST"))
        .and(path(
            "/graphspaces/DEFAULT/graphs/hugegraph/schema/indexlabels",
        ))
        .respond_with(ResponseTemplate::new(202).set_body_json(json!({
            "task_id": 42
        })))
        .mount(&server)
        .await;

    Mock::given(method("DELETE"))
        .and(path(
            "/graphspaces/DEFAULT/graphs/hugegraph/schema/indexlabels/personByAge",
        ))
        .respond_with(ResponseTemplate::new(202).set_body_json(json!({
            "task_id": 43
        })))
        .mount(&server)
        .await;

    Mock::given(method("POST"))
        .and(path("/gremlin"))
        .respond_with(ResponseTemplate::new(200).set_body_json(json!({
            "status": { "code": 200, "message": "" },
            "result": { "data": [1] }
        })))
        .mount(&server)
        .await;

    Mock::given(method("POST"))
        .and(path("/graphspaces/DEFAULT/graphs/hugegraph/cypher"))
        .respond_with(ResponseTemplate::new(200).set_body_json(json!({
            "results": [{ "name": "alice" }]
        })))
        .mount(&server)
        .await;

    let mut ud = BTreeMap::new();
    ud.insert("min".to_owned(), json!(0));
    let pk_res = client
        .schema()
        .update_property_key_userdata("age", &ud, UserdataAction::Append)
        .await
        .unwrap();
    assert_eq!(pk_res["userdata"]["min"], json!(0));

    client
        .schema()
        .update_index_label_userdata("personByAge", &ud, UserdataAction::Eliminate)
        .await
        .unwrap();

    let il = IndexLabel {
        name: "personByAge".to_owned(),
        base_type: IndexBaseType::VertexLabel,
        base_value: "person".to_owned(),
        index_type: IndexType::Range,
        fields: vec!["age".to_owned()],
        user_data: BTreeMap::new(),
    };
    assert_eq!(
        client.schema().create_index_label_task(&il).await.unwrap(),
        Some(42)
    );
    assert_eq!(
        client
            .schema()
            .delete_index_label_task("personByAge")
            .await
            .unwrap(),
        Some(43)
    );

    run_session_queries(&client).await;
    let arc_client = Arc::new(client);
    run_session_queries(&arc_client).await;
}

#[tokio::test]
async fn write_type_olap_secondary_auth_constructors_ssrf_and_ensure_schema() {
    let wt_json = serde_json::to_string(&WriteType::OlapSecondary).unwrap();
    assert_eq!(wt_json, "\"OLAP_SECONDARY\"");
    assert_eq!(
        serde_json::from_str::<WriteType>(&wt_json).unwrap(),
        WriteType::OlapSecondary
    );

    let _b = Auth::basic("u", "p");
    let _t = Auth::token("tok");
    let _tl = Auth::token_login("admin", "secret");

    let err = Client::builder("http://127.0.0.1:8080")
        .outbound_policy(OutboundPolicy::strict_public())
        .auth(Auth::token_login("admin", "secret"))
        .build()
        .unwrap_err();
    assert_eq!(err.kind, ErrorKind::Validation);

    let server = MockServer::start().await;
    let client = connect_gs_client(&server).await;

    Mock::given(method("GET"))
        .and(path(
            "/graphspaces/DEFAULT/graphs/hugegraph/schema/propertykeys/age",
        ))
        .respond_with(ResponseTemplate::new(200).set_body_json(json!({
            "name": "age",
            "data_type": "INT",
            "cardinality": "SINGLE",
            "aggregate_type": "NONE",
            "write_type": "OLTP"
        })))
        .mount(&server)
        .await;

    Mock::given(method("GET"))
        .and(path(
            "/graphspaces/DEFAULT/graphs/hugegraph/schema/vertexlabels/person",
        ))
        .respond_with(ResponseTemplate::new(404).set_body_json(json!({ "message": "not found" })))
        .mount(&server)
        .await;
    Mock::given(method("POST"))
        .and(path(
            "/graphspaces/DEFAULT/graphs/hugegraph/schema/vertexlabels",
        ))
        .respond_with(ResponseTemplate::new(201).set_body_json(json!({
            "name": "person",
            "id_strategy": "PRIMARY_KEY",
            "primary_keys": ["name"],
            "properties": ["name", "age"]
        })))
        .mount(&server)
        .await;

    Mock::given(method("GET"))
        .and(path(
            "/graphspaces/DEFAULT/graphs/hugegraph/schema/edgelabels/knows",
        ))
        .respond_with(ResponseTemplate::new(404).set_body_json(json!({ "message": "not found" })))
        .mount(&server)
        .await;
    Mock::given(method("POST"))
        .and(path(
            "/graphspaces/DEFAULT/graphs/hugegraph/schema/edgelabels",
        ))
        .respond_with(ResponseTemplate::new(201).set_body_json(json!({
            "name": "knows",
            "source_label": "person",
            "target_label": "person",
            "frequency": "SINGLE"
        })))
        .mount(&server)
        .await;

    Mock::given(method("GET"))
        .and(path(
            "/graphspaces/DEFAULT/graphs/hugegraph/schema/indexlabels/personByAge",
        ))
        .respond_with(ResponseTemplate::new(404).set_body_json(json!({ "message": "not found" })))
        .mount(&server)
        .await;
    Mock::given(method("POST"))
        .and(path(
            "/graphspaces/DEFAULT/graphs/hugegraph/schema/indexlabels",
        ))
        .respond_with(ResponseTemplate::new(202).set_body_json(json!({ "task_id": 77 })))
        .mount(&server)
        .await;

    let pk = PropertyKey {
        name: "age".to_owned(),
        data_type: DataType::Int,
        cardinality: Cardinality::Single,
        aggregate_type: AggregateType::None,
        write_type: WriteType::Oltp,
        user_data: BTreeMap::new(),
    };
    assert_eq!(
        client.schema().ensure_property_key(&pk).await.unwrap().name,
        "age"
    );

    let vl = VertexLabel {
        name: "person".to_owned(),
        id_strategy: hugegraph_model::IdStrategySpec::PrimaryKey {
            primary_keys: vec!["name".to_owned()],
        },
        properties: vec!["name".to_owned(), "age".to_owned()],
        nullable_keys: Vec::new(),
        ttl: 0,
        ttl_start_time: None,
        enable_label_index: true,
        user_data: BTreeMap::new(),
    };
    assert_eq!(
        client.schema().ensure_vertex_label(&vl).await.unwrap().name,
        "person"
    );

    let el = EdgeLabel {
        name: "knows".to_owned(),
        source_label: "person".to_owned(),
        target_label: "person".to_owned(),
        frequency: Frequency::Single,
        properties: Vec::new(),
        sort_keys: Vec::new(),
        nullable_keys: Vec::new(),
        ttl: 0,
        ttl_start_time: None,
        enable_label_index: true,
        user_data: BTreeMap::new(),
    };
    assert_eq!(
        client.schema().ensure_edge_label(&el).await.unwrap().name,
        "knows"
    );

    let il = IndexLabel {
        name: "personByAge".to_owned(),
        base_type: IndexBaseType::VertexLabel,
        base_value: "person".to_owned(),
        index_type: IndexType::Range,
        fields: vec!["age".to_owned()],
        user_data: BTreeMap::new(),
    };
    assert_eq!(
        client.schema().ensure_index_label(&il).await.unwrap().name,
        "personByAge"
    );
}
