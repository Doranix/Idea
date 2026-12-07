use thiserror::Error;
use uuid::Uuid;

use crate::models::NodeType;

pub type PmResult<T> = Result<T, PmError>;

#[derive(Debug, Error)]
pub enum PmError {
    #[error("Помилка бази даних SQLite: {0}")]
    Database(#[from] rusqlite::Error),

    #[error("Помилка введення/виведення: {0}")]
    Io(#[from] std::io::Error),

    #[error("Помилка серіалізації TOML: {0}")]
    TomlSerialize(#[from] toml::ser::Error),

    #[error("Помилка читання TOML: {0}")]
    TomlDeserialize(#[from] toml::de::Error),

    #[error("Помилка JSON: {0}")]
    Json(#[from] serde_json::Error),

    #[error("Невалідні вхідні дані: {0}")]
    Validation(String),

    #[error("Об'єкт не знайдено ({kind}: {id})")]
    NotFound { kind: &'static str, id: Uuid },

    #[error("Профіль '{0}' не знайдено")]
    ProfileNotFound(String),

    #[error("Профіль '{0}' уже існує")]
    ProfileAlreadyExists(String),

    #[error("Неприпустиме вкладення: вузол типу {child:?} не може бути дочірнім для {parent:?}")]
    InvalidHierarchy {
        parent: Option<NodeType>,
        child: NodeType,
    },

    #[error("Операція створює циклічне посилання в дереві вузлів")]
    CycleDetected,

    #[error("Неможливо підняти дочірні елементи на рівень вище: {0}")]
    PromoteNotAllowed(String),

    #[error("Для видалення вузла з дочірніми елементами необхідно обрати стратегію видалення")]
    DeleteStrategyRequired,

    #[error("Немає видаленого кроку для відновлення (Undo)")]
    NothingToUndo,

    #[error("Неможливо відновити крок: батьківський вузол {0} більше не існує")]
    UndoParentMissing(Uuid),

    #[error("Файл бази даних має новішу версію схеми ({found}), ніж підтримує ця версія застосунку ({supported})")]
    UnsupportedSchemaVersion { found: u32, supported: u32 },

    #[error("Файл не є валідною базою даних Менеджера проєктів: {0}")]
    InvalidDatabaseFile(String),

    #[error("Помилка імпорту Markdown (рядок {line}): {message}")]
    MarkdownParse { line: usize, message: String },
}
