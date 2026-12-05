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

use hugegraph::common::Result;
use hugegraph::loader::source::RecordRow;
use hugegraph::loader::{FieldTransform, RhaiTransform};

fn main() -> Result<()> {
    let transform = RhaiTransform::compile(
        r#"
        row.name = row.name.trim();
        row
        "#,
    )?;

    let mut fields = BTreeMap::new();
    fields.insert("name".to_owned(), "  marko  ".to_owned());
    let mut row = RecordRow {
        unit_id: "inline".to_owned(),
        line_number: 1,
        byte_offset: 0,
        fields,
        raw: String::new(),
    };

    transform.apply(&mut row)?;
    println!("normalized name={:?}", row.fields.get("name"));
    Ok(())
}
