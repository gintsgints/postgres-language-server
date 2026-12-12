use std::str::FromStr;

use bpaf::Bpaf;
use pgls_configuration_macros::{Merge, Partial};
pub use pgls_migrations::MigrationTool;
use serde::{Deserialize, Serialize};

/// The configuration of the migration files
#[derive(Clone, Debug, Deserialize, Eq, Partial, PartialEq, Serialize)]
#[partial(derive(Bpaf, Clone, Eq, PartialEq, Merge))]
#[partial(serde(rename_all = "camelCase", default, deny_unknown_fields))]
#[partial(cfg_attr(feature = "schema", derive(schemars::JsonSchema)))]
pub struct MigrationsConfiguration {
    /// The directory where the migration files are stored
    #[partial(bpaf(long("migrations-dir")))]
    pub migrations_dir: String,

    /// Ignore the migrations up to this version, in the version format of the migration tool: a
    /// number like `20250301120000`, or a string like `"0042"`. The version of a migration is the
    /// number its file name starts with.
    #[partial(bpaf(long("after"), argument("VERSION")))]
    pub after: MigrationVersion,

    /// The migration tool that runs the migration files: "supabase", "dbmate", "goose" or "none".
    /// The marker comments of the tool split a migration file into up and down sections, which
    /// are analysed as migrations of their own: `-- migrate:up` and `-- migrate:down` of dbmate,
    /// `-- +goose Up` and `-- +goose Down` of goose. The Supabase CLI runs every file as one
    /// migration. Default: "none", every file is one migration.
    #[partial(bpaf(long("migration-tool")))]
    pub tool: Option<MigrationTool>,

    /// If `false`, the down sections of migration files are not linted. Default: `true`.
    #[partial(bpaf(long("lint-down"), argument("true|false")))]
    pub lint_down: bool,

    /// Whether the statements of a file without migration sections run in a transaction:
    /// "unknown", "transaction" or "autocommit". With "autocommit", each statement outside
    /// `BEGIN` and `COMMIT` runs in a transaction of its own, like psql runs a file. With
    /// "unknown", a file with more than one statement is assumed to run in a transaction, since
    /// migration tools usually run each migration in one. The markers of a migration section
    /// decide it for the section. Default: "unknown".
    #[partial(bpaf(long("transaction-mode"), argument("unknown|transaction|autocommit")))]
    pub transaction_mode: Option<MigrationTransactionMode>,
}

impl Default for MigrationsConfiguration {
    fn default() -> Self {
        Self {
            migrations_dir: String::new(),
            after: MigrationVersion::default(),
            tool: None,
            lint_down: true,
            transaction_mode: None,
        }
    }
}

impl MigrationsConfiguration {
    /// The migration tool, or "none" if `tool` isn't set.
    pub fn migration_tool(&self) -> MigrationTool {
        self.tool.unwrap_or_default()
    }
}

impl PartialMigrationsConfiguration {
    /// The migration tool, or "none" if `tool` isn't set.
    pub fn migration_tool(&self) -> MigrationTool {
        self.tool.unwrap_or_default()
    }
}

/// Like the `Merge` derive of an enum: the tool of the other configuration wins.
impl crate::Merge for MigrationTool {
    fn merge_with(&mut self, other: Self) {
        *self = other;
    }
}

/// Whether the statements of a file without migration sections run in a transaction.
#[derive(Clone, Copy, Debug, Default, Deserialize, Eq, PartialEq, Serialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[serde(rename_all = "camelCase")]
pub enum MigrationTransactionMode {
    /// Not known (default). A file with more than one statement is assumed to run in a
    /// transaction.
    #[default]
    Unknown,
    /// The statements run in a transaction.
    Transaction,
    /// Each statement outside `BEGIN` and `COMMIT` runs in a transaction of its own.
    Autocommit,
}

/// The value of `--transaction-mode`.
impl FromStr for MigrationTransactionMode {
    type Err = &'static str;

    fn from_str(s: &str) -> Result<Self, Self::Err> {
        match s {
            "unknown" => Ok(Self::Unknown),
            "transaction" => Ok(Self::Transaction),
            "autocommit" => Ok(Self::Autocommit),
            _ => Err(
                "Value not supported for the transaction mode. Use 'unknown', 'transaction' or 'autocommit'.",
            ),
        }
    }
}

/// Like the `Merge` derive of an enum: the mode of the other configuration wins.
impl crate::Merge for MigrationTransactionMode {
    fn merge_with(&mut self, other: Self) {
        *self = other;
    }
}

/// The version of a migration, as the configuration writes it: a number, or a string that the
/// migration tool reads in its own format.
#[derive(Clone, Debug, Deserialize, Eq, Merge, PartialEq, Serialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[serde(untagged)]
pub enum MigrationVersion {
    Number(u64),
    Text(String),
}

impl Default for MigrationVersion {
    fn default() -> Self {
        Self::Number(0)
    }
}

impl MigrationVersion {
    /// The version as text, like a migration file writes it.
    pub fn text(&self) -> String {
        match self {
            Self::Number(number) => number.to_string(),
            Self::Text(text) => text.clone(),
        }
    }
}

impl FromStr for MigrationVersion {
    type Err = &'static str;

    fn from_str(s: &str) -> Result<Self, Self::Err> {
        Ok(s.parse()
            .map_or_else(|_| Self::Text(s.to_string()), Self::Number))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn deserializes_the_tool() {
        let config: PartialMigrationsConfiguration =
            serde_json::from_str(r#"{ "tool": "goose", "lintDown": false }"#)
                .expect("migrations configuration should deserialize");
        assert_eq!(config.migration_tool(), MigrationTool::Goose);
        assert_eq!(config.lint_down, Some(false));

        let config: PartialMigrationsConfiguration =
            serde_json::from_str(r#"{ "tool": "supabase" }"#)
                .expect("migrations configuration should deserialize");
        assert_eq!(config.migration_tool(), MigrationTool::Supabase);

        let config = MigrationsConfiguration::from(PartialMigrationsConfiguration::default());
        assert_eq!(config.migration_tool(), MigrationTool::Plain);
        assert!(config.lint_down);
    }

    #[test]
    fn after_is_a_number_or_a_string() {
        let after = |json: &str| {
            serde_json::from_str::<PartialMigrationsConfiguration>(json)
                .expect("migrations configuration should deserialize")
                .after
        };
        assert_eq!(
            after(r#"{ "after": 20250301120000 }"#),
            Some(MigrationVersion::Number(20250301120000))
        );
        assert_eq!(
            after(r#"{ "after": "0042" }"#),
            Some(MigrationVersion::Text("0042".into()))
        );
        assert_eq!(
            "0042".parse::<MigrationVersion>(),
            Ok(MigrationVersion::Number(42))
        );
        assert_eq!(
            "v1".parse::<MigrationVersion>(),
            Ok(MigrationVersion::Text("v1".into()))
        );
        assert!(
            serde_json::from_str::<PartialMigrationsConfiguration>(r#"{ "after": -1 }"#).is_err()
        );
    }

    #[test]
    fn deserializes_the_transaction_mode() {
        let config: PartialMigrationsConfiguration =
            serde_json::from_str(r#"{ "transactionMode": "autocommit" }"#)
                .expect("migrations configuration should deserialize");
        assert_eq!(
            config.transaction_mode,
            Some(MigrationTransactionMode::Autocommit)
        );
        assert!(
            serde_json::from_str::<PartialMigrationsConfiguration>(
                r#"{ "transactionMode": "maybe" }"#
            )
            .is_err()
        );
        let config = MigrationsConfiguration::from(PartialMigrationsConfiguration::default());
        assert_eq!(config.transaction_mode, None);
    }

    #[test]
    fn rejects_unknown_tools() {
        assert!(
            serde_json::from_str::<PartialMigrationsConfiguration>(r#"{ "tool": "flyway" }"#)
                .is_err()
        );
    }
}
