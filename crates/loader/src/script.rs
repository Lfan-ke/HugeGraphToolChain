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

use hugegraph_common::{Error, ErrorKind, Result};
use rhai::{AST, Dynamic, Engine, Map, Scope};

use crate::source::RecordRow;
use crate::transform::FieldTransform;

#[derive(Debug)]
pub struct RhaiTransform {
    engine: Engine,
    ast: AST,
}

impl RhaiTransform {
    pub fn compile(script: &str) -> Result<Self> {
        let mut engine = Engine::new();
        engine.set_max_operations(10_000);
        engine.set_max_call_levels(16);
        let ast = engine
            .compile(script)
            .map_err(|e| Error::new(ErrorKind::Validation, format!("rhai compile error: {e}")))?;
        Ok(Self { engine, ast })
    }
}

impl FieldTransform for RhaiTransform {
    fn apply(&self, row: &mut RecordRow) -> Result<()> {
        let mut map = Map::new();
        for (k, v) in &row.fields {
            map.insert(k.as_str().into(), Dynamic::from(v.clone()));
        }
        let mut scope = Scope::new();
        scope.push("row", map);
        let result: Dynamic = self
            .engine
            .eval_ast_with_scope(&mut scope, &self.ast)
            .map_err(|e| Error::new(ErrorKind::Validation, format!("rhai runtime error: {e}")))?;

        let updated = if let Some(m) = result.try_cast::<Map>() {
            m
        } else if let Some(m) = scope.get_value::<Map>("row") {
            m
        } else {
            return Ok(());
        };
        row.fields.clear();
        for (k, v) in updated {
            row.fields.insert(k.to_string(), v.to_string());
        }
        Ok(())
    }
}
