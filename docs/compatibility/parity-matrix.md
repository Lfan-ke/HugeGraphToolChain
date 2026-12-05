# HugeGraph Protocol Parity Matrix

Generated from `tests/contracts/` by `cargo run --manifest-path dev/xtask/Cargo.toml -- parity-matrix`.

| Capability | Upstream | Rust Target | Status | Notes |
| :---: | :---: | :---: | :---: | :---: |
| auth.login (v1.8) | LoginAPI#login | AuthHandle::login | PASS | profile=modern |
| cypher.execute (v1.7) | CypherAPI#execute | CypherHandle::execute | PASS | profile=graphspace |
| graph.edges.batch (v1.5) | EdgesAPI#create | GraphHandle::create_edges | PASS | profile=legacy |
| graph.vertices.batch (v1.5) | VerticesAPI#create | GraphHandle::create_vertices | PASS | profile=legacy |
| graphspaces.create (v1.7) | GraphSpaceAPI#create | SpacesHandle::create | PASS | profile=graphspace |
| gremlin.execute (v1.5) | GremlinAPI#execute | GremlinHandle::execute_raw | PASS | profile=legacy |
| schema.edge_label.create (v1.5) | SchemaAPI#addEdgeLabel | SchemaHandle::create_edge_label | PASS | profile=legacy |
| schema.index_label.create (v1.5) | SchemaAPI#addIndexLabel | SchemaHandle::create_index_label | PASS | profile=legacy |
| schema.property_key.create (v1.5) | PropertyKeyAPI#create | SchemaHandle::create_property_key | PASS | profile=legacy |
| schema.property_key.create_decimal (v1.8) | PropertyKeyAPI#createDecimal | SchemaHandle::create_property_key | PASS | profile=modern |
| schema.vertex_label.create (v1.5) | SchemaAPI#addVertexLabel | SchemaHandle::create_vertex_label | PASS | profile=legacy |
| tasks.list (v1.7) | TaskAPI#list | TasksHandle::list | PASS | profile=graphspace |
| traverser.kout (v1.7) | KoutAPI#post | TraverserHandle::kout | PASS | profile=graphspace |
| variables.set (v1.8) | VariablesAPI#set | VariablesHandle::set | PASS | profile=modern |
| versions.get (v1.5) | VersionAPI#get | Client::version | PASS | profile=legacy |
