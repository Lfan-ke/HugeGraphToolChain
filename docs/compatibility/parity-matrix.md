# HugeGraph Protocol Parity Matrix

Generated from `tests/contracts/` by `cargo run --manifest-path dev/xtask/Cargo.toml -- parity-matrix`.

| Capability | Upstream | Rust Target | Status | Notes |
| :---: | :---: | :---: | :---: | :---: |
| auth.login (v1.8) | LoginAPI#login | AuthHandle::login | PASS | profile=modern |
| cypher.execute (v1.7) | CypherAPI#execute | CypherHandle::execute | PASS | profile=graphspace |
| graphspaces.create (v1.7) | GraphSpaceAPI#create | SpacesHandle::create | PASS | profile=graphspace |
| gremlin.execute (v1.5) | GremlinAPI#execute | GremlinHandle::execute_raw | PASS | profile=legacy |
| schema.property_key.create (v1.5) | PropertyKeyAPI#create | SchemaHandle::create_property_key | PASS | profile=legacy |
| schema.property_key.create_decimal (v1.8) | PropertyKeyAPI#createDecimal | SchemaHandle::create_property_key | PASS | profile=modern |
| versions.get (v1.5) | VersionAPI#get | Client::version | PASS | profile=legacy |
