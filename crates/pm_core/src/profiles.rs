use std::path::{Path, PathBuf};

use chrono::Utc;
use directories::ProjectDirs;
use serde::{Deserialize, Serialize};
use uuid::Uuid;

use crate::db;
use crate::error::{PmError, PmResult};
use crate::manager::ProjectManager;
use crate::models::{AttachMode, ProfileAvailability, ProfileEntry, ProfileInfo};

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
struct RegistryFile {
    active_profile_id: Option<Uuid>,
    #[serde(default)]
    profiles: Vec<ProfileEntry>,
}

/// Manages local isolated user profiles (`<profile>.db`) and the TOML profile registry.
#[derive(Debug, Clone)]
pub struct ProfileRegistry {
    config_file: PathBuf,
    profiles_dir: PathBuf,
    state: RegistryFile,
}

impl ProfileRegistry {
    /// Loads (or initializes) the registry in standard OS XDG directories.
    pub fn load_default() -> PmResult<Self> {
        let proj_dirs = ProjectDirs::from("dev", "antigravity", "project-manager").ok_or_else(
            || PmError::Validation("Не вдалося визначити системні директорії користувача".into()),
        )?;
        let config_dir = proj_dirs.config_dir().to_path_buf();
        let data_dir = proj_dirs.data_local_dir().join("profiles");
        Self::load_from_dirs(config_dir, data_dir)
    }

    /// Loads (or initializes) the registry using explicit directories (useful for tests/portable runs).
    pub fn load_from_dirs(config_dir: PathBuf, profiles_dir: PathBuf) -> PmResult<Self> {
        std::fs::create_dir_all(&config_dir)?;
        std::fs::create_dir_all(&profiles_dir)?;

        let config_file = config_dir.join("profiles.toml");
        let state = if config_file.exists() {
            let raw = std::fs::read_to_string(&config_file)?;
            toml::from_str(&raw)?
        } else {
            RegistryFile::default()
        };

        let mut registry = Self {
            config_file,
            profiles_dir,
            state,
        };

        // Ensure at least one default profile exists on first launch.
        if registry.state.profiles.is_empty() {
            registry.create_profile("Основний")?;
        } else if registry.state.active_profile_id.is_none() {
            registry.state.active_profile_id = registry.state.profiles.first().map(|p| p.id);
            registry.save()?;
        }

        Ok(registry)
    }

    pub fn profiles_dir(&self) -> &Path {
        &self.profiles_dir
    }

    pub fn config_file(&self) -> &Path {
        &self.config_file
    }

    pub fn list_profiles(&self) -> Vec<ProfileInfo> {
        self.state
            .profiles
            .iter()
            .map(|entry| ProfileInfo {
                availability: if entry.db_path.exists() {
                    ProfileAvailability::Available
                } else {
                    ProfileAvailability::MissingFile
                },
                is_active: self.state.active_profile_id == Some(entry.id),
                entry: entry.clone(),
            })
            .collect()
    }

    pub fn active_profile(&self) -> PmResult<&ProfileEntry> {
        let active_id = self.state.active_profile_id.ok_or_else(|| {
            PmError::ProfileNotFound("Активний профіль не обрано".into())
        })?;
        self.get_profile(active_id)
    }

    pub fn get_profile(&self, id: Uuid) -> PmResult<&ProfileEntry> {
        self.state
            .profiles
            .iter()
            .find(|p| p.id == id)
            .ok_or_else(|| PmError::ProfileNotFound(id.to_string()))
    }

    pub fn set_active_profile(&mut self, id: Uuid) -> PmResult<&ProfileEntry> {
        if !self.state.profiles.iter().any(|p| p.id == id) {
            return Err(PmError::ProfileNotFound(id.to_string()));
        }
        self.state.active_profile_id = Some(id);
        self.save()?;
        self.get_profile(id)
    }

    /// Creates a brand new isolated SQLite profile and initializes its schema.
    pub fn create_profile(&mut self, name: &str) -> PmResult<ProfileEntry> {
        let trimmed = name.trim();
        if trimmed.is_empty() {
            return Err(PmError::Validation(
                "Назва профілю не може бути порожньою".into(),
            ));
        }
        if self
            .state
            .profiles
            .iter()
            .any(|p| p.name.eq_ignore_ascii_case(trimmed))
        {
            return Err(PmError::ProfileAlreadyExists(trimmed.to_string()));
        }

        let id = Uuid::now_v7();
        let file_name = format!("{}_{}.db", slugify(trimmed), &id.simple().to_string()[..8]);
        let db_path = self.profiles_dir.join(file_name);

        // Initialize database schema immediately so the file is valid on disk.
        let conn = db::open_file(&db_path)?;
        drop(conn);

        let entry = ProfileEntry {
            id,
            name: trimmed.to_string(),
            db_path,
            is_external_link: false,
            created_at: Utc::now(),
        };

        self.state.profiles.push(entry.clone());
        if self.state.active_profile_id.is_none() {
            self.state.active_profile_id = Some(id);
        }
        self.save()?;
        Ok(entry)
    }

    /// Attaches an external `.db` file as a new profile (`Copy` into profiles dir or `Link` in-place).
    pub fn attach_external_db(
        &mut self,
        name: &str,
        source_path: &Path,
        mode: AttachMode,
    ) -> PmResult<ProfileEntry> {
        let trimmed = name.trim();
        if trimmed.is_empty() {
            return Err(PmError::Validation(
                "Назва профілю не може бути порожньою".into(),
            ));
        }
        if self
            .state
            .profiles
            .iter()
            .any(|p| p.name.eq_ignore_ascii_case(trimmed))
        {
            return Err(PmError::ProfileAlreadyExists(trimmed.to_string()));
        }

        // Validate external SQLite file before registering it.
        db::validate_database_file(source_path)?;

        let id = Uuid::now_v7();
        let (db_path, is_external_link) = match mode {
            AttachMode::Copy => {
                let file_name =
                    format!("{}_{}.db", slugify(trimmed), &id.simple().to_string()[..8]);
                let dest = self.profiles_dir.join(file_name);
                // Use SQLite online backup to safely capture WAL contents if any.
                let src_conn = db::open_file(source_path)?;
                db::backup_connection_to(&src_conn, &dest)?;
                (dest, false)
            }
            AttachMode::Link => (source_path.to_path_buf(), true),
        };

        let entry = ProfileEntry {
            id,
            name: trimmed.to_string(),
            db_path,
            is_external_link,
            created_at: Utc::now(),
        };

        self.state.profiles.push(entry.clone());
        self.save()?;
        Ok(entry)
    }

    /// Opens a `ProjectManager` for the specified profile.
    pub fn open_profile(&self, id: Uuid) -> PmResult<ProjectManager> {
        let entry = self.get_profile(id)?;
        if entry.is_external_link && !entry.db_path.exists() {
            return Err(PmError::InvalidDatabaseFile(format!(
                "Зовнішній файл профілю '{}' недоступний: {}",
                entry.name,
                entry.db_path.display()
            )));
        }
        ProjectManager::open_file(&entry.db_path)
    }

    /// Opens a `ProjectManager` for the currently active profile.
    pub fn open_active(&self) -> PmResult<ProjectManager> {
        let active_id = self.active_profile()?.id;
        self.open_profile(active_id)
    }

    /// Safely restores a profile's database from `backup_path`:
    /// validates the backup file, creates a temporary `.bak` safety copy, replaces the target `.db`,
    /// removes stale `-wal`/`-shm` sidecars, and returns a freshly opened `ProjectManager`.
    ///
    /// Caller MUST drop any active `ProjectManager` holding a connection to `profile_id`
    /// before invoking this method.
    pub fn restore_profile_from_backup(
        &self,
        profile_id: Uuid,
        backup_path: &Path,
    ) -> PmResult<ProjectManager> {
        let entry = self.get_profile(profile_id)?;
        db::validate_database_file(backup_path)?;

        let target = &entry.db_path;
        let safety_bak = target.with_extension("db.safety-bak");
        if safety_bak.exists() {
            let _ = std::fs::remove_file(&safety_bak);
        }

        if target.exists() {
            std::fs::copy(target, &safety_bak)?;
        }

        // Clean sidecars before replacing.
        db::remove_wal_sidecars(target);

        let restore_attempt = (|| -> PmResult<ProjectManager> {
            let src = db::open_file(backup_path)?;
            db::backup_connection_to(&src, target)?;
            drop(src);
            ProjectManager::open_file(target)
        })();

        match restore_attempt {
            Ok(pm) => {
                let _ = std::fs::remove_file(&safety_bak);
                Ok(pm)
            }
            Err(err) => {
                // Roll back to safety backup if anything failed.
                if safety_bak.exists() {
                    db::remove_wal_sidecars(target);
                    let _ = std::fs::rename(&safety_bak, target);
                }
                Err(err)
            }
        }
    }

    /// Removes a profile from the registry (and deletes the `.db` file if `delete_file` is true
    /// and the profile is NOT an external link).
    pub fn delete_profile(&mut self, id: Uuid, delete_file: bool) -> PmResult<()> {
        if self.state.profiles.len() <= 1 {
            return Err(PmError::Validation(
                "Неможливо видалити єдиний профіль".into(),
            ));
        }

        let idx = self
            .state
            .profiles
            .iter()
            .position(|p| p.id == id)
            .ok_or_else(|| PmError::ProfileNotFound(id.to_string()))?;
        let removed = self.state.profiles.remove(idx);

        if self.state.active_profile_id == Some(id) {
            self.state.active_profile_id = self.state.profiles.first().map(|p| p.id);
        }
        self.save()?;

        if delete_file && !removed.is_external_link && removed.db_path.exists() {
            db::remove_wal_sidecars(&removed.db_path);
            let _ = std::fs::remove_file(&removed.db_path);
        }
        Ok(())
    }

    fn save(&self) -> PmResult<()> {
        let serialized = toml::to_string_pretty(&self.state)?;
        let tmp = self.config_file.with_extension("toml.tmp");
        std::fs::write(&tmp, serialized)?;
        std::fs::rename(&tmp, &self.config_file)?;
        Ok(())
    }
}

fn slugify(input: &str) -> String {
    let mut slug = String::new();
    for ch in input.chars() {
        if ch.is_ascii_alphanumeric() {
            slug.push(ch.to_ascii_lowercase());
        } else if matches!(ch, ' ' | '-' | '_') && !slug.ends_with('_') && !slug.is_empty() {
            slug.push('_');
        }
    }
    let trimmed = slug.trim_matches('_');
    if trimmed.is_empty() {
        "profile".to_string()
    } else {
        trimmed.chars().take(32).collect()
    }
}
