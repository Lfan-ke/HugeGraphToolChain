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

use std::path::PathBuf;
use std::time::Duration;

use clap::{Parser, Subcommand, ValueEnum};
use hugegraph_backup::{
    ArchiveFormatMode, AuthRestoreConflictStrategy, BackupCompression, JsonFormatter,
    JsonlFormatter, KgDumpFormatter,
};
use hugegraph_client::{AuthConfig, Client};
use hugegraph_common::{Error, ErrorKind, Result, SecretString, parse_properties_file};
use hugegraph_loader::{
    EdgeMapping, FileFormat, LoadMapping, LoadProgressEvent, LoaderBuilder, LoaderConfig,
    SourceSpec, VertexMapping,
};
use hugegraph_model::{
    AggregateType, Cardinality, DataType, EdgeLabel, Frequency, GraphMode, GraphSpaceCreateRequest,
    IdStrategySpec, PropertyKey, SchemaSpec, VertexLabel, WriteType,
};
use hugegraph_tools::{
    BackupOps, BackupRequest, DoctorOps, ExitCode, GraphOps, OutputFormat, QueryOps,
    RestoreRequest, SchemaOps, SpaceOps, TaskOps, format_output, map_error_to_exit_code,
};
use serde_json::json;
use tokio_util::sync::CancellationToken;

#[derive(Debug, Clone, Copy, ValueEnum)]
pub enum FormatArg {
    Table,
    Json,
    Ndjson,
}

impl From<FormatArg> for OutputFormat {
    fn from(value: FormatArg) -> Self {
        match value {
            FormatArg::Table => Self::Table,
            FormatArg::Json => Self::Json,
            FormatArg::Ndjson => Self::Ndjson,
        }
    }
}

#[derive(Debug, Clone, Copy, ValueEnum)]
pub enum CompressionArg {
    None,
    Gzip,
    #[cfg(feature = "zstd")]
    Zstd,
}

impl From<CompressionArg> for BackupCompression {
    fn from(value: CompressionArg) -> Self {
        match value {
            CompressionArg::None => Self::None,
            CompressionArg::Gzip => Self::Gzip,
            #[cfg(feature = "zstd")]
            CompressionArg::Zstd => Self::Zstd,
        }
    }
}

#[derive(Debug, Clone, Copy, ValueEnum)]
pub enum BackupTypesArg {
    All,
    Schema,
    Vertex,
    Edge,
}

impl BackupTypesArg {
    fn flags(self) -> (bool, bool, bool) {
        match self {
            Self::All => (true, true, true),
            Self::Schema => (true, false, false),
            Self::Vertex => (false, true, false),
            Self::Edge => (false, false, true),
        }
    }
}

#[derive(Debug, Clone, Copy, ValueEnum)]
pub enum BackupLayoutArg {
    Native,
    Java,
}

impl From<BackupLayoutArg> for ArchiveFormatMode {
    fn from(value: BackupLayoutArg) -> Self {
        match value {
            BackupLayoutArg::Native => Self::NativeV1,
            BackupLayoutArg::Java => Self::LegacyJava,
        }
    }
}

#[derive(Debug, Clone, Copy, ValueEnum)]
pub enum DumpFormatterArg {
    Json,
    Jsonl,
    Kg,
}

#[derive(Debug, Clone, Copy, ValueEnum)]
pub enum AuthConflictArg {
    Skip,
    Overwrite,
    Fail,
}

impl From<AuthConflictArg> for AuthRestoreConflictStrategy {
    fn from(value: AuthConflictArg) -> Self {
        match value {
            AuthConflictArg::Skip => Self::Skip,
            AuthConflictArg::Overwrite => Self::Overwrite,
            AuthConflictArg::Fail => Self::Fail,
        }
    }
}

#[derive(Debug, Parser)]
#[command(name = "hugegraph", version, about = "Apache HugeGraph Rust CLI")]
pub struct Cli {
    #[arg(
        long,
        env = "HUGEGRAPH_URL",
        default_value = "http://127.0.0.1:8080",
        global = true
    )]
    pub url: String,
    #[arg(long, env = "HUGEGRAPH_GRAPHSPACE", global = true)]
    pub graphspace: Option<String>,
    #[arg(
        long,
        env = "HUGEGRAPH_GRAPH",
        default_value = "hugegraph",
        global = true
    )]
    pub graph: String,
    #[arg(long, env = "HUGEGRAPH_USER", global = true)]
    pub user: Option<String>,
    #[arg(long, env = "HUGEGRAPH_PASSWORD", global = true)]
    pub password: Option<String>,
    #[arg(long, env = "HUGEGRAPH_TOKEN", global = true)]
    pub token: Option<String>,
    #[arg(long, env = "HUGEGRAPH_CA_CERT", global = true)]
    pub ca_cert: Option<PathBuf>,
    #[arg(
        long,
        env = "HUGEGRAPH_TIMEOUT_SECS",
        default_value_t = 30,
        global = true
    )]
    pub timeout_secs: u64,
    #[arg(long, env = "HUGEGRAPH_FORMAT", value_enum, default_value_t = FormatArg::Table, global = true)]
    pub format: FormatArg,
    #[command(subcommand)]
    pub command: RootCommand,
}

#[derive(Debug, Subcommand)]
pub enum RootCommand {
    Version,
    Doctor {
        #[arg(long)]
        unlock_loading: bool,
    },
    Graph {
        #[command(subcommand)]
        cmd: GraphSubcmd,
    },
    Schema {
        #[command(subcommand)]
        cmd: SchemaSubcmd,
    },
    Task {
        #[command(subcommand)]
        cmd: TaskSubcmd,
    },
    Gremlin {
        #[command(subcommand)]
        cmd: GremlinSubcmd,
    },
    Cypher {
        #[command(subcommand)]
        cmd: CypherSubcmd,
    },
    Space {
        #[command(subcommand)]
        cmd: SpaceSubcmd,
    },
    Backup {
        #[arg(short, long)]
        directory: PathBuf,
        #[arg(long, default_value = "snapshot")]
        snapshot_id: String,
        #[arg(long, value_enum, default_value_t = CompressionArg::Gzip)]
        compression: CompressionArg,
        #[arg(long, default_value_t = 10000)]
        shard_size: usize,
        #[arg(long, value_enum, default_value_t = BackupLayoutArg::Native)]
        layout: BackupLayoutArg,
        #[arg(long, value_enum, default_value_t = BackupTypesArg::All)]
        types: BackupTypesArg,
        #[arg(long)]
        incremental: Option<String>,
        #[arg(long)]
        retention: Option<usize>,
    },
    Restore {
        #[arg(short, long)]
        directory: PathBuf,
        #[arg(long, default_value_t = 500)]
        batch_size: usize,
        #[arg(long, value_enum, default_value_t = BackupTypesArg::All)]
        types: BackupTypesArg,
        #[arg(long)]
        clean: bool,
        #[arg(long, default_value_t = 3)]
        retry: usize,
        #[arg(long, default_value_t = 4)]
        threads: usize,
    },
    Migrate {
        #[arg(long)]
        target_url: String,
        #[arg(long, default_value = "hugegraph")]
        target_graph: String,
        #[arg(long)]
        target_graphspace: Option<String>,
        #[arg(long, default_value_t = 500)]
        batch_size: usize,
    },
    Dump {
        #[arg(short, long)]
        directory: PathBuf,
        #[arg(long, value_enum, default_value_t = DumpFormatterArg::Jsonl)]
        formatter: DumpFormatterArg,
    },
    AuthBackup {
        #[arg(short, long)]
        directory: PathBuf,
    },
    AuthRestore {
        #[arg(short, long)]
        directory: PathBuf,
        #[arg(long, value_enum, default_value_t = AuthConflictArg::Skip)]
        strategy: AuthConflictArg,
    },
    Load {
        #[arg(short, long)]
        file: PathBuf,
        #[arg(long)]
        loading_mode: bool,
        #[arg(long)]
        checkpoint: Option<PathBuf>,
        #[arg(long)]
        failure_file: Option<PathBuf>,
        #[arg(long)]
        retry_failures: Option<PathBuf>,
        #[arg(long)]
        json_progress: bool,
    },
    Import {
        file: PathBuf,
        #[arg(long)]
        edges: bool,
        #[arg(long)]
        label: String,
        #[arg(long)]
        id_field: Option<String>,
        #[arg(long)]
        source_field: Option<String>,
        #[arg(long)]
        source_label: Option<String>,
        #[arg(long)]
        target_field: Option<String>,
        #[arg(long)]
        target_label: Option<String>,
        #[arg(long, default_value_t = 500)]
        batch_size: usize,
        #[arg(long, default_value_t = 4)]
        threads: usize,
    },
    // Java hugegraph-tools compatibility aliases.
    #[command(name = "graph-list", hide = true)]
    GraphList,
    #[command(name = "graph-get", hide = true)]
    GraphGet {
        name: String,
    },
    #[command(name = "graph-create", hide = true)]
    GraphCreate {
        name: String,
    },
    #[command(name = "graph-clone", hide = true)]
    GraphClone {
        name: String,
        clone_from: String,
    },
    #[command(name = "graph-clear", hide = true)]
    GraphClear {
        name: String,
        confirm: String,
    },
    #[command(name = "graph-drop", hide = true)]
    GraphDrop {
        name: String,
        confirm: String,
    },
    #[command(name = "graph-mode-get", hide = true)]
    GraphModeGet,
    #[command(name = "graph-mode-set", hide = true)]
    GraphModeSet {
        mode: String,
    },
    #[command(name = "task-list", hide = true)]
    TaskList,
    #[command(name = "task-get", hide = true)]
    TaskGet {
        id: i64,
    },
    #[command(name = "task-cancel", hide = true)]
    TaskCancel {
        id: i64,
    },
    #[command(name = "task-delete", hide = true)]
    TaskDelete {
        id: i64,
    },
    #[command(name = "task-clear", hide = true)]
    TaskClear,
    #[command(name = "gremlin-execute", hide = true)]
    GremlinExecute {
        script: String,
    },
    #[command(name = "gremlin-schedule", hide = true)]
    GremlinSchedule {
        script: String,
    },
}

#[derive(Debug, Subcommand)]
pub enum GraphSubcmd {
    List,
    Get {
        name: String,
    },
    Create {
        name: String,
        #[arg(long)]
        config: Option<PathBuf>,
    },
    Clone {
        name: String,
        clone_from: String,
    },
    Clear {
        name: String,
        #[arg(default_value = "I'm sure to delete all data")]
        confirm: String,
    },
    Drop {
        name: String,
        #[arg(default_value = "I'm sure to drop the graph")]
        confirm: String,
    },
    ModeGet,
    ModeSet {
        mode: String,
    },
}

#[derive(Debug, Subcommand)]
pub enum SchemaSubcmd {
    Show,
    Apply {
        file: PathBuf,
    },
    ApplyGroovy {
        file: PathBuf,
        #[arg(long)]
        server_groovy: bool,
    },
    Diff {
        file: PathBuf,
    },
    Export {
        file: PathBuf,
    },
    PropertyKey {
        #[arg(long)]
        name: String,
        #[arg(long, default_value = "TEXT")]
        data_type: String,
    },
    VertexLabel {
        #[arg(long)]
        name: String,
        #[arg(long, default_value = "AUTOMATIC")]
        id_strategy: String,
        #[arg(long, value_delimiter = ',')]
        properties: Vec<String>,
        #[arg(long, value_delimiter = ',')]
        primary_keys: Vec<String>,
    },
    EdgeLabel {
        #[arg(long)]
        name: String,
        #[arg(long)]
        source: String,
        #[arg(long)]
        target: String,
        #[arg(long, value_delimiter = ',')]
        properties: Vec<String>,
    },
}

#[derive(Debug, Subcommand)]
pub enum TaskSubcmd {
    List,
    Get { id: i64 },
    Cancel { id: i64 },
    Delete { id: i64 },
    Clear,
    Wait { id: i64 },
}

#[derive(Debug, Subcommand)]
pub enum GremlinSubcmd {
    Exec { script: String },
    Schedule { script: String },
}

#[derive(Debug, Subcommand)]
pub enum CypherSubcmd {
    Exec { query: String },
    Schedule { query: String },
}

#[derive(Debug, Subcommand)]
pub enum SpaceSubcmd {
    List,
    Get { name: String },
    Create { name: String },
    Delete { name: String },
}

pub async fn run(cli: Cli) -> ExitCode {
    match run_inner(cli).await {
        Ok(code) => code,
        Err(err) => {
            eprintln!("error: {err}");
            map_error_to_exit_code(&err)
        }
    }
}

async fn build_client(cli: &Cli) -> Result<Client> {
    let mut builder = Client::builder(&cli.url)
        .graph(&cli.graph)
        .timeout(Duration::from_secs(cli.timeout_secs));
    if let Some(ca) = &cli.ca_cert {
        builder = builder.ca_cert_path(ca)?;
    }
    if let Some(gs) = &cli.graphspace {
        builder = builder.graphspace(gs);
    }
    if let Some(tok) = &cli.token {
        builder = builder.auth(AuthConfig::Token(SecretString::new(tok)));
    } else if let (Some(u), Some(p)) = (&cli.user, &cli.password) {
        builder = builder.auth(AuthConfig::Basic {
            username: u.clone(),
            password: SecretString::new(p),
        });
    }
    builder.connect().await
}

fn parse_graph_mode(raw: &str) -> Result<GraphMode> {
    match raw.to_ascii_uppercase().as_str() {
        "NONE" => Ok(GraphMode::None),
        "RESTORING" => Ok(GraphMode::Restoring),
        "MERGING" => Ok(GraphMode::Merging),
        "LOADING" => Ok(GraphMode::Loading),
        _ => Err(Error::new(ErrorKind::Validation, "invalid graph mode")
            .with_field("mode")
            .with_value(raw)),
    }
}

async fn run_inner(cli: Cli) -> Result<ExitCode> {
    let fmt: OutputFormat = cli.format.into();
    let client = build_client(&cli).await?;
    let mut exit_code = ExitCode::Ok;

    let out = match cli.command {
        RootCommand::Version => format_output(&client.version().await?, fmt)?,
        RootCommand::Doctor { unlock_loading } => {
            let report = DoctorOps { client: &client }
                .diagnose(unlock_loading)
                .await?;
            format_output(&report, fmt)?
        }
        RootCommand::Graph { cmd } => run_graph(&client, cmd, fmt).await?,
        RootCommand::GraphList => run_graph(&client, GraphSubcmd::List, fmt).await?,
        RootCommand::GraphGet { name } => {
            run_graph(&client, GraphSubcmd::Get { name }, fmt).await?
        }
        RootCommand::GraphCreate { name } => {
            run_graph(&client, GraphSubcmd::Create { name, config: None }, fmt).await?
        }
        RootCommand::GraphClone { name, clone_from } => {
            run_graph(&client, GraphSubcmd::Clone { name, clone_from }, fmt).await?
        }
        RootCommand::GraphClear { name, confirm } => {
            run_graph(&client, GraphSubcmd::Clear { name, confirm }, fmt).await?
        }
        RootCommand::GraphDrop { name, confirm } => {
            run_graph(&client, GraphSubcmd::Drop { name, confirm }, fmt).await?
        }
        RootCommand::GraphModeGet => run_graph(&client, GraphSubcmd::ModeGet, fmt).await?,
        RootCommand::GraphModeSet { mode } => {
            run_graph(&client, GraphSubcmd::ModeSet { mode }, fmt).await?
        }
        RootCommand::Schema { cmd } => match cmd {
            SchemaSubcmd::Show => format_output(&SchemaOps { client: &client }.show().await?, fmt)?,
            SchemaSubcmd::Apply { file } => {
                let raw = tokio::fs::read_to_string(&file).await.map_err(|e| {
                    Error::new(ErrorKind::Io, e.to_string()).with_file(file.display().to_string())
                })?;
                let spec = load_schema_spec(&file, &raw)?;
                let diff = SchemaOps { client: &client }.apply(&spec).await?;
                format_output(
                    &json!({
                        "created_property_keys": diff.create_property_keys.len(),
                        "created_vertex_labels": diff.create_vertex_labels.len(),
                        "created_edge_labels": diff.create_edge_labels.len(),
                        "created_index_labels": diff.create_index_labels.len(),
                    }),
                    fmt,
                )?
            }
            SchemaSubcmd::ApplyGroovy {
                file,
                server_groovy,
            } => {
                let raw = tokio::fs::read_to_string(&file).await.map_err(|e| {
                    Error::new(ErrorKind::Io, e.to_string()).with_file(file.display().to_string())
                })?;
                if server_groovy {
                    let data = QueryOps { client: &client }.gremlin(&raw).await?;
                    format_output(&json!({ "server_groovy": true, "data": data }), fmt)?
                } else {
                    let diff = SchemaOps { client: &client }.apply_groovy(&raw).await?;
                    format_output(
                        &json!({
                            "created_property_keys": diff.create_property_keys.len(),
                            "created_vertex_labels": diff.create_vertex_labels.len(),
                            "created_edge_labels": diff.create_edge_labels.len(),
                            "created_index_labels": diff.create_index_labels.len(),
                        }),
                        fmt,
                    )?
                }
            }
            SchemaSubcmd::Diff { file } => {
                let raw = tokio::fs::read_to_string(&file).await.map_err(|e| {
                    Error::new(ErrorKind::Io, e.to_string()).with_file(file.display().to_string())
                })?;
                let spec = load_schema_spec(&file, &raw)?;
                let diff = SchemaOps { client: &client }.diff(&spec).await?;
                format_output(
                    &json!({
                        "create_property_keys": diff.create_property_keys.len(),
                        "create_vertex_labels": diff.create_vertex_labels.len(),
                        "create_edge_labels": diff.create_edge_labels.len(),
                        "create_index_labels": diff.create_index_labels.len(),
                    }),
                    fmt,
                )?
            }
            SchemaSubcmd::Export { file } => {
                let snap = SchemaOps { client: &client }.show().await?;
                let bytes = serde_json::to_vec_pretty(&snap)
                    .map_err(|e| Error::new(ErrorKind::Codec, e.to_string()))?;
                hugegraph_common::write_atomic(&file, &bytes)?;
                format_output(&json!({ "exported": file.display().to_string() }), fmt)?
            }
            SchemaSubcmd::PropertyKey { name, data_type } => {
                let dt: DataType = serde_json::from_value(json!(data_type.to_ascii_uppercase()))
                    .map_err(|e| {
                        Error::new(ErrorKind::Validation, format!("invalid data_type: {e}"))
                    })?;
                let pk = PropertyKey {
                    name,
                    data_type: dt,
                    cardinality: Cardinality::Single,
                    aggregate_type: AggregateType::None,
                    write_type: WriteType::Oltp,
                    user_data: Default::default(),
                };
                let created = client.schema().create_property_key(&pk).await?;
                format_output(&created, fmt)?
            }
            SchemaSubcmd::VertexLabel {
                name,
                id_strategy,
                properties,
                primary_keys,
            } => {
                let strategy = match id_strategy.to_ascii_uppercase().as_str() {
                    "AUTOMATIC" => IdStrategySpec::Automatic,
                    "PRIMARY_KEY" => IdStrategySpec::PrimaryKey { primary_keys },
                    "CUSTOMIZE_STRING" => IdStrategySpec::CustomizeString,
                    "CUSTOMIZE_NUMBER" => IdStrategySpec::CustomizeNumber,
                    "CUSTOMIZE_UUID" => IdStrategySpec::CustomizeUuid,
                    other => {
                        return Err(Error::new(
                            ErrorKind::Validation,
                            format!("unknown id_strategy '{other}'"),
                        ));
                    }
                };
                let vl = VertexLabel {
                    name,
                    id_strategy: strategy,
                    properties,
                    nullable_keys: Vec::new(),
                    ttl: 0,
                    ttl_start_time: None,
                    enable_label_index: true,
                    user_data: Default::default(),
                };
                let created = client.schema().create_vertex_label(&vl).await?;
                format_output(&created, fmt)?
            }
            SchemaSubcmd::EdgeLabel {
                name,
                source,
                target,
                properties,
            } => {
                let el = EdgeLabel {
                    name,
                    source_label: source,
                    target_label: target,
                    frequency: Frequency::Single,
                    properties,
                    sort_keys: Vec::new(),
                    nullable_keys: Vec::new(),
                    ttl: 0,
                    ttl_start_time: None,
                    enable_label_index: true,
                    user_data: Default::default(),
                };
                let created = client.schema().create_edge_label(&el).await?;
                format_output(&created, fmt)?
            }
        },
        RootCommand::Task { cmd } => run_task(&client, cmd, fmt).await?,
        RootCommand::TaskList => run_task(&client, TaskSubcmd::List, fmt).await?,
        RootCommand::TaskGet { id } => run_task(&client, TaskSubcmd::Get { id }, fmt).await?,
        RootCommand::TaskCancel { id } => run_task(&client, TaskSubcmd::Cancel { id }, fmt).await?,
        RootCommand::TaskDelete { id } => run_task(&client, TaskSubcmd::Delete { id }, fmt).await?,
        RootCommand::TaskClear => run_task(&client, TaskSubcmd::Clear, fmt).await?,
        RootCommand::Gremlin { cmd } => match cmd {
            GremlinSubcmd::Exec { script } => {
                format_output(&QueryOps { client: &client }.gremlin(&script).await?, fmt)?
            }
            GremlinSubcmd::Schedule { script } => {
                let id = QueryOps { client: &client }
                    .gremlin_schedule(&script)
                    .await?;
                format_output(&json!({ "task_id": id }), fmt)?
            }
        },
        RootCommand::GremlinExecute { script } => {
            format_output(&QueryOps { client: &client }.gremlin(&script).await?, fmt)?
        }
        RootCommand::GremlinSchedule { script } => {
            let id = QueryOps { client: &client }
                .gremlin_schedule(&script)
                .await?;
            format_output(&json!({ "task_id": id }), fmt)?
        }
        RootCommand::Cypher { cmd } => match cmd {
            CypherSubcmd::Exec { query } => {
                format_output(&QueryOps { client: &client }.cypher(&query).await?, fmt)?
            }
            CypherSubcmd::Schedule { query } => {
                let id = QueryOps { client: &client }.cypher_schedule(&query).await?;
                format_output(&json!({ "task_id": id }), fmt)?
            }
        },
        RootCommand::Space { cmd } => {
            let ops = SpaceOps { client: &client };
            match cmd {
                SpaceSubcmd::List => format_output(&ops.list().await?, fmt)?,
                SpaceSubcmd::Get { name } => format_output(&ops.get(&name).await?, fmt)?,
                SpaceSubcmd::Create { name } => {
                    let gs = ops
                        .create(&GraphSpaceCreateRequest {
                            name,
                            nickname: None,
                            description: None,
                            cpu_limit: None,
                            memory_limit: None,
                            storage_limit: None,
                        })
                        .await?;
                    format_output(&gs, fmt)?
                }
                SpaceSubcmd::Delete { name } => {
                    ops.delete(&name).await?;
                    format_output(&json!({ "deleted": name }), fmt)?
                }
            }
        }
        RootCommand::Backup {
            directory,
            snapshot_id,
            compression,
            shard_size,
            layout,
            types,
            incremental,
            retention,
        } => {
            let (include_schema, include_vertices, include_edges) = types.flags();
            let summary = BackupOps { client: &client }
                .backup(&BackupRequest {
                    directory,
                    snapshot_id,
                    compression: compression.into(),
                    shard_size,
                    include_schema,
                    include_vertices,
                    include_edges,
                    layout: layout.into(),
                    parent_snapshot_id: incremental,
                    retention,
                })
                .await?;
            format_output(&summary, fmt)?
        }
        RootCommand::Restore {
            directory,
            batch_size,
            types,
            clean,
            retry,
            threads: _,
        } => {
            let (include_schema, include_vertices, include_edges) = types.flags();
            let summary = BackupOps { client: &client }
                .restore(&RestoreRequest {
                    directory,
                    include_schema,
                    include_vertices,
                    include_edges,
                    batch_size,
                    clean,
                    retry,
                })
                .await?;
            format_output(&summary, fmt)?
        }
        RootCommand::Migrate {
            target_url,
            target_graph,
            target_graphspace,
            batch_size,
        } => {
            let mut b = Client::builder(target_url).graph(target_graph);
            if let Some(gs) = target_graphspace {
                b = b.graphspace(gs);
            }
            let target = b.connect().await?;
            let summary = BackupOps { client: &client }
                .migrate(&target, batch_size)
                .await?;
            format_output(&summary, fmt)?
        }
        RootCommand::Dump {
            directory,
            formatter,
        } => {
            let ops = BackupOps { client: &client };
            let summary = match formatter {
                DumpFormatterArg::Json => ops.dump(&directory, &JsonFormatter).await?,
                DumpFormatterArg::Jsonl => ops.dump(&directory, &JsonlFormatter).await?,
                DumpFormatterArg::Kg => ops.dump(&directory, &KgDumpFormatter).await?,
            };
            format_output(&summary, fmt)?
        }
        RootCommand::AuthBackup { directory } => {
            let bundle = BackupOps { client: &client }
                .auth_backup(&directory)
                .await?;
            format_output(&bundle, fmt)?
        }
        RootCommand::AuthRestore {
            directory,
            strategy,
        } => {
            let restored = BackupOps { client: &client }
                .auth_restore(&directory, strategy.into())
                .await?;
            format_output(&json!({ "restored_groups": restored }), fmt)?
        }
        RootCommand::Load {
            file,
            loading_mode,
            checkpoint,
            failure_file,
            retry_failures,
            json_progress,
        } => {
            let (report, cancelled) = if let Some(fail_path) = retry_failures {
                (
                    LoaderBuilder::retry_failures(&client, &fail_path, 500).await?,
                    false,
                )
            } else {
                let mapping = LoadMapping::from_file(&file)?;
                let cancel = spawn_ctrl_c_cancel();
                let mut builder = LoaderBuilder::new(client, mapping).with_config(LoaderConfig {
                    loading_mode,
                    checkpoint_path: checkpoint,
                    failure_path: failure_file,
                    ..LoaderConfig::default()
                });
                if json_progress {
                    builder = builder.on_progress(std::sync::Arc::new(|ev| {
                        let line = match ev {
                            LoadProgressEvent::VerticesCommitted(n) => {
                                json!({ "event": "vertices_committed", "count": n })
                            }
                            LoadProgressEvent::EdgesCommitted(n) => {
                                json!({ "event": "edges_committed", "count": n })
                            }
                            LoadProgressEvent::FailureRecorded(line_no) => {
                                json!({ "event": "failure_recorded", "line": line_no })
                            }
                        };
                        eprintln!("{line}");
                    }));
                }
                let report = builder.run(cancel.clone()).await?;
                (report, cancel.is_cancelled())
            };
            if cancelled {
                exit_code = ExitCode::Interrupted;
            } else if report.failures > 0 {
                exit_code = ExitCode::PartialFailure;
            }
            format_output(
                &json!({
                    "vertices_loaded": report.vertices_loaded,
                    "edges_loaded": report.edges_loaded,
                    "failures": report.failures,
                }),
                fmt,
            )?
        }
        RootCommand::Import {
            file,
            edges,
            label,
            id_field,
            source_field,
            source_label,
            target_field,
            target_label,
            batch_size,
            threads,
        } => {
            let src = SourceSpec {
                id: "cli".to_owned(),
                kind: "file".to_owned(),
                path: file.display().to_string(),
                format: FileFormat::Csv,
                header: Vec::new(),
                skipped_regex: None,
            };
            let mut mapping = LoadMapping {
                sources: vec![src],
                ..LoadMapping::default()
            };
            if edges {
                let s_field = source_field.ok_or_else(|| {
                    Error::new(ErrorKind::Validation, "--source-field required for edges")
                })?;
                let t_field = target_field.ok_or_else(|| {
                    Error::new(ErrorKind::Validation, "--target-field required for edges")
                })?;
                let s_label = source_label.unwrap_or_else(|| "person".to_owned());
                let t_label = target_label.unwrap_or_else(|| s_label.clone());
                mapping.edges.push(EdgeMapping {
                    source: "cli".to_owned(),
                    label,
                    source_label: s_label,
                    target_label: t_label,
                    source_field: s_field,
                    target_field: t_field,
                    ..EdgeMapping::default()
                });
            } else {
                mapping.vertices.push(VertexMapping {
                    source: "cli".to_owned(),
                    label,
                    id_field,
                    ..VertexMapping::default()
                });
            }
            let cancel = spawn_ctrl_c_cancel();
            let report = LoaderBuilder::new(client, mapping)
                .with_config(LoaderConfig {
                    batch_size: batch_size.max(1),
                    workers: threads.max(1),
                    ..LoaderConfig::default()
                })
                .run(cancel.clone())
                .await?;
            if cancel.is_cancelled() {
                exit_code = ExitCode::Interrupted;
            } else if report.failures > 0 {
                exit_code = ExitCode::PartialFailure;
            }
            format_output(
                &json!({
                    "vertices_loaded": report.vertices_loaded,
                    "edges_loaded": report.edges_loaded,
                    "failures": report.failures,
                }),
                fmt,
            )?
        }
    };
    println!("{out}");
    Ok(exit_code)
}

fn spawn_ctrl_c_cancel() -> CancellationToken {
    let token = CancellationToken::new();
    let child = token.clone();
    tokio::spawn(async move {
        #[cfg(unix)]
        {
            use tokio::signal::unix::{SignalKind, signal};
            if let Ok(mut sigterm) = signal(SignalKind::terminate()) {
                tokio::select! {
                    _ = tokio::signal::ctrl_c() => {}
                    _ = sigterm.recv() => {}
                }
            } else {
                let _ = tokio::signal::ctrl_c().await;
            }
        }
        #[cfg(not(unix))]
        {
            let _ = tokio::signal::ctrl_c().await;
        }
        child.cancel();
    });
    token
}

async fn run_graph(client: &Client, cmd: GraphSubcmd, fmt: OutputFormat) -> Result<String> {
    let ops = GraphOps { client };
    match cmd {
        GraphSubcmd::List => format_output(&ops.list().await?, fmt),
        GraphSubcmd::Get { name } => format_output(&ops.get(&name).await?, fmt),
        GraphSubcmd::Create { name, config } => {
            let body = if let Some(path) = config {
                let props = parse_properties_file(&path)?;
                json!(props)
            } else {
                json!({})
            };
            format_output(&ops.create(&name, &body).await?, fmt)
        }
        GraphSubcmd::Clone { name, clone_from } => {
            format_output(&ops.clone_graph(&name, &clone_from).await?, fmt)
        }
        GraphSubcmd::Clear { name, confirm } => {
            ops.clear(&name, &confirm).await?;
            format_output(&json!({ "cleared": name }), fmt)
        }
        GraphSubcmd::Drop { name, confirm } => {
            ops.drop(&name, &confirm).await?;
            format_output(&json!({ "dropped": name }), fmt)
        }
        GraphSubcmd::ModeGet => format_output(&ops.mode().await?, fmt),
        GraphSubcmd::ModeSet { mode } => {
            let parsed = parse_graph_mode(&mode)?;
            format_output(&ops.set_mode(parsed).await?, fmt)
        }
    }
}

async fn run_task(client: &Client, cmd: TaskSubcmd, fmt: OutputFormat) -> Result<String> {
    let ops = TaskOps { client };
    match cmd {
        TaskSubcmd::List => format_output(&ops.list(None).await?, fmt),
        TaskSubcmd::Get { id } => format_output(&ops.get(id).await?, fmt),
        TaskSubcmd::Cancel { id } => {
            ops.cancel(id).await?;
            format_output(&json!({ "cancelled": id }), fmt)
        }
        TaskSubcmd::Delete { id } => {
            ops.delete(id).await?;
            format_output(&json!({ "deleted": id }), fmt)
        }
        TaskSubcmd::Clear => {
            let count = ops.clear_completed().await?;
            format_output(&json!({ "deleted_tasks": count }), fmt)
        }
        TaskSubcmd::Wait { id } => {
            let info = ops
                .wait(id, Duration::from_secs(1), CancellationToken::new())
                .await?;
            format_output(&info, fmt)
        }
    }
}

fn load_schema_spec(path: &std::path::Path, raw: &str) -> Result<SchemaSpec> {
    let ext = path
        .extension()
        .and_then(|s| s.to_str())
        .map(str::to_ascii_lowercase);
    match ext.as_deref() {
        Some("toml") => toml::from_str::<SchemaSpec>(raw).map_err(|e| {
            Error::new(ErrorKind::Validation, format!("invalid TOML schema: {e}"))
                .with_file(path.display().to_string())
        }),
        Some("json") => serde_json::from_str::<SchemaSpec>(raw).map_err(|e| {
            Error::new(ErrorKind::Validation, format!("invalid JSON schema: {e}"))
                .with_file(path.display().to_string())
        }),
        _ => hugegraph_model::schema::groovy::parse_groovy_schema(raw),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_modern_and_legacy_java_aliases() {
        let modern =
            Cli::try_parse_from(["hugegraph", "--format", "json", "graph", "list"]).unwrap();
        assert!(matches!(
            modern.command,
            RootCommand::Graph {
                cmd: GraphSubcmd::List
            }
        ));

        let legacy = Cli::try_parse_from(["hugegraph", "graph-list"]).unwrap();
        assert!(matches!(legacy.command, RootCommand::GraphList));

        let gremlin_alias =
            Cli::try_parse_from(["hugegraph", "gremlin-execute", "g.V().count()"]).unwrap();
        assert!(matches!(
            gremlin_alias.command,
            RootCommand::GremlinExecute { .. }
        ));
    }
}
