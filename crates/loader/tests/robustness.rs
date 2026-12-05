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

use hugegraph_loader::{FieldTransform, NullNormalizeTransform, RecordRow, TrimTransform};
use proptest::prelude::*;

proptest! {
    #[test]
    fn trim_transform_is_idempotent(val in ".*") {
        let mut row = RecordRow {
            unit_id: "u1".to_owned(),
            line_number: 1,
            byte_offset: 0,
            fields: BTreeMap::from([("k".to_owned(), val)]),
            raw: String::new(),
        };
        let t = TrimTransform;
        t.apply(&mut row).unwrap();
        let once = row.fields.get("k").cloned().unwrap();
        t.apply(&mut row).unwrap();
        let twice = row.fields.get("k").cloned().unwrap();
        prop_assert_eq!(once, twice);
    }

    #[test]
    fn null_normalize_removes_matching_tokens(token in "[a-zA-Z0-9_]{1,12}", keep in "[a-zA-Z0-9_]{1,12}") {
        prop_assume!(token != keep);
        let mut row = RecordRow {
            unit_id: "u1".to_owned(),
            line_number: 1,
            byte_offset: 0,
            fields: BTreeMap::from([
                ("drop_me".to_owned(), token.clone()),
                ("keep_me".to_owned(), keep.clone()),
            ]),
            raw: String::new(),
        };
        let t = NullNormalizeTransform {
            null_tokens: vec![token],
        };
        t.apply(&mut row).unwrap();
        prop_assert!(!row.fields.contains_key("drop_me"));
        prop_assert_eq!(row.fields.get("keep_me").map(String::as_str), Some(keep.as_str()));
    }
}
