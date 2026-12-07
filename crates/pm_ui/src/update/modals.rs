use iced::Task;
use pm_core::{AttachMode, DeleteStrategy};
use rfd::FileDialog;

use crate::message::Message;
use crate::state::{App, Modal, ToastKind};

impl App {
    pub(super) fn update_modals(&mut self, message: Message) -> Task<Message> {
        match message {
            // --- Local SQLite Aspect & Question Library Editor ---
            Message::OpenAspectLibraryModal => {
                self.menu_open = false;
                if let Some(first) = self.all_aspects.first().cloned() {
                    self.load_library_aspect(&first.key);
                }
                self.active_modal = Some(Modal::AspectLibrary);
                Task::none()
            }
            Message::SelectLibraryAspect(key) => {
                self.load_library_aspect(&key);
                Task::none()
            }
            Message::StartNewLibraryAspect => {
                self.lib_selected_key = None;
                self.lib_questions.clear();
                self.lib_aspect_title.clear();
                self.lib_aspect_hint.clear();
                self.lib_aspect_anchor.clear();
                self.lib_aspect_color = "#58B8D8".into();
                Task::none()
            }
            Message::LibAspectTitleChanged(v) => {
                self.lib_aspect_title = v;
                Task::none()
            }
            Message::LibAspectHintChanged(v) => {
                self.lib_aspect_hint = v;
                Task::none()
            }
            Message::LibAspectAnchorChanged(v) => {
                self.lib_aspect_anchor = v;
                Task::none()
            }
            Message::LibAspectColorChanged(v) => {
                self.lib_aspect_color = v;
                Task::none()
            }
            Message::SaveLibraryAspect => {
                let key_opt = self.lib_selected_key.clone();
                let res = self.pm.as_mut().map(|pm| {
                    pm.upsert_aspect(
                        key_opt.as_deref(),
                        &self.lib_aspect_title,
                        &self.lib_aspect_hint,
                        &self.lib_aspect_anchor,
                        &self.lib_aspect_color,
                    )
                });
                match res {
                    Some(Ok(saved)) => {
                        self.refresh_all();
                        self.load_library_aspect(&saved.key);
                        self.show_toast(
                            format!("Аспект «{}» збережено в локальній бібліотеці", saved.title),
                            ToastKind::Success,
                        );
                    }
                    Some(Err(e)) => self.show_toast(e.to_string(), ToastKind::Error),
                    None => {}
                }
                Task::none()
            }
            Message::DeleteCustomLibraryAspect(key) => {
                let res = self.pm.as_mut().map(|pm| pm.delete_custom_aspect(&key));
                match res {
                    Some(Ok(())) => {
                        self.refresh_all();
                        if let Some(first) = self.all_aspects.first().cloned() {
                            self.load_library_aspect(&first.key);
                        }
                        self.show_toast("Власний аспект видалено", ToastKind::Success);
                    }
                    Some(Err(e)) => self.show_toast(e.to_string(), ToastKind::Warning),
                    None => {}
                }
                Task::none()
            }
            Message::LibQuestionLabelChanged(v) => {
                self.lib_q_label = v;
                Task::none()
            }
            Message::LibQuestionPromptChanged(v) => {
                self.lib_q_prompt = v;
                Task::none()
            }
            Message::LibQuestionPlaceholderChanged(v) => {
                self.lib_q_placeholder = v;
                Task::none()
            }
            Message::LibQuestionTierChanged(t) => {
                self.lib_q_tier = t;
                Task::none()
            }
            Message::AddLibraryQuestion => {
                if let Some(aspect_key) = self.lib_selected_key.clone() {
                    let res = self.pm.as_mut().map(|pm| {
                        pm.upsert_aspect_question(
                            &aspect_key,
                            None,
                            &self.lib_q_label,
                            &self.lib_q_prompt,
                            &self.lib_q_placeholder,
                            self.lib_q_tier,
                        )
                    });
                    match res {
                        Some(Ok(_)) => {
                            self.lib_q_label.clear();
                            self.lib_q_prompt.clear();
                            self.lib_q_placeholder.clear();
                            self.refresh_all();
                            self.load_library_aspect(&aspect_key);
                            self.show_toast("Питання додано до пулу аспекту", ToastKind::Success);
                        }
                        Some(Err(e)) => self.show_toast(e.to_string(), ToastKind::Error),
                        None => {}
                    }
                }
                Task::none()
            }
            Message::DeleteLibraryQuestion(q_key) => {
                let aspect_key = self.lib_selected_key.clone();
                let res = self.pm.as_mut().map(|pm| pm.delete_aspect_question(&q_key));
                match res {
                    Some(Ok(())) => {
                        self.refresh_all();
                        if let Some(k) = aspect_key {
                            self.load_library_aspect(&k);
                        }
                        self.show_toast("Питання прибрано з пулу", ToastKind::Success);
                    }
                    Some(Err(e)) => self.show_toast(e.to_string(), ToastKind::Error),
                    None => {}
                }
                Task::none()
            }


            // --- Rename & Delete Idea ---
            Message::OpenRenameModal => {
                if let Some(p) = &self.detail_passport {
                    self.rename_title = p.project.title.clone();
                    self.rename_desc = p.project.short_description.clone();
                    self.active_modal = Some(Modal::RenameIdea);
                }
                Task::none()
            }
            Message::RenameTitleChanged(v) => {
                self.rename_title = v;
                Task::none()
            }
            Message::RenameDescChanged(v) => {
                self.rename_desc = v;
                Task::none()
            }
            Message::SubmitRename => {
                if let Some(pid) = self.open_bubble_id {
                    let res = self.pm.as_mut().map(|pm| {
                        pm.update_node_basic(pid, &self.rename_title, &self.rename_desc)
                    });
                    match res {
                        Some(Ok(_)) => {
                            self.active_modal = None;
                            self.refresh_all();
                            self.show_toast("Назву ідеї оновлено", ToastKind::Success);
                        }
                        Some(Err(e)) => self.show_toast(e.to_string(), ToastKind::Error),
                        None => {}
                    }
                }
                Task::none()
            }
            Message::RequestDeleteIdea(node_id) => {
                let info = self.pm.as_ref().and_then(|pm| {
                    let node = pm.get_node(node_id).ok()?;
                    let impact = pm.inspect_delete_impact(node_id).ok()?;
                    Some((node.title, impact))
                });
                if let Some((title, impact)) = info {
                    self.active_modal = Some(Modal::SafeDelete {
                        impact,
                        node_title: title,
                    });
                }
                Task::none()
            }
            Message::ConfirmDeleteIdea(node_id) => {
                let res = self
                    .pm
                    .as_mut()
                    .map(|pm| pm.delete_node(node_id, Some(DeleteStrategy::DeleteWithChildren)));
                match res {
                    Some(Ok(_)) => {
                        self.active_modal = None;
                        if self.open_bubble_id == Some(node_id) {
                            self.pending_answer_save = None;
                            self.open_bubble_id = None;
                            self.detail_passport = None;
                        }
                        self.refresh_all();
                        self.save_current_layout();
                        self.show_toast("Ідею видалено з простору", ToastKind::Success);
                    }
                    Some(Err(e)) => self.show_toast(e.to_string(), ToastKind::Error),
                    None => {}
                }
                Task::none()
            }

            // --- Profiles, Backup, Restore, Markdown Export ---
            Message::OpenProfilesModal => {
                self.menu_open = false;
                self.active_modal = Some(Modal::Profiles);
                Task::none()
            }
            Message::SwitchProfile(name) => {
                self.flush_pending_answer_save();
                self.save_current_layout();
                let target_id = self
                    .profiles
                    .iter()
                    .find(|p| p.entry.name == name)
                    .map(|p| p.entry.id);
                let Some(profile_id) = target_id else {
                    self.show_toast(format!("Профіль «{name}» не знайдено"), ToastKind::Error);
                    return Task::none();
                };
                self.pm = None;
                match self.registry.set_active_profile(profile_id) {
                    Ok(_) => match self.registry.open_active() {
                        Ok(pm) => {
                            self.pm = Some(pm);
                            self.open_bubble_id = None;
                            self.detail_passport = None;
                            self.physics.bubbles.clear();
                            self.physics.reset_camera();
                            self.active_modal = None;
                            self.refresh_all();
                            self.load_saved_layout();
                            self.show_toast(
                                format!("Активовано профіль «{name}»"),
                                ToastKind::Success,
                            );
                        }
                        Err(e) => self.show_toast(e.to_string(), ToastKind::Error),
                    },
                    Err(e) => self.show_toast(e.to_string(), ToastKind::Error),
                }
                Task::none()
            }
            Message::NewProfileNameChanged(v) => {
                self.new_profile_name = v;
                Task::none()
            }
            Message::CreateProfile => {
                let name = self.new_profile_name.trim().to_string();
                match self.registry.create_profile(&name) {
                    Ok(info) => {
                        self.new_profile_name.clear();
                        self.profiles = self.registry.list_profiles();
                        return self.update(Message::SwitchProfile(info.name));
                    }
                    Err(e) => self.show_toast(e.to_string(), ToastKind::Error),
                }
                Task::none()
            }
            Message::AttachProfileNameChanged(v) => {
                self.attach_profile_name = v;
                Task::none()
            }
            Message::AttachExternalDb { copy_into_managed } => {
                let picked = FileDialog::new()
                    .add_filter("SQLite DB", &["db", "sqlite", "sqlite3"])
                    .pick_file();
                if let Some(path) = picked {
                    let name = if self.attach_profile_name.trim().is_empty() {
                        path.file_stem()
                            .and_then(|s| s.to_str())
                            .unwrap_or("Зовнішній")
                            .to_string()
                    } else {
                        self.attach_profile_name.trim().to_string()
                    };
                    let mode = if copy_into_managed {
                        AttachMode::Copy
                    } else {
                        AttachMode::Link
                    };
                    match self.registry.attach_external_db(&name, &path, mode) {
                        Ok(info) => {
                            self.attach_profile_name.clear();
                            self.profiles = self.registry.list_profiles();
                            return self.update(Message::SwitchProfile(info.name));
                        }
                        Err(e) => self.show_toast(e.to_string(), ToastKind::Error),
                    }
                }
                Task::none()
            }
            Message::BackupActiveProfile => {
                self.flush_pending_answer_save();
                let default_name = format!("{}-backup.db", self.active_profile_name);
                if let Some(dest) = FileDialog::new()
                    .set_file_name(&default_name)
                    .add_filter("SQLite DB", &["db"])
                    .save_file()
                    && let Some(pm) = self.pm.as_ref()
                {
                    match pm.backup_to(&dest) {
                        Ok(()) => self.show_toast(
                            format!("Бекап збережено: {}", dest.display()),
                            ToastKind::Success,
                        ),
                        Err(e) => self.show_toast(e.to_string(), ToastKind::Error),
                    }
                }
                Task::none()
            }
            Message::RestoreActiveProfile => {
                if let Some(src) = FileDialog::new()
                    .add_filter("SQLite DB", &["db", "sqlite"])
                    .pick_file()
                    && let Ok(active) = self.registry.active_profile().cloned()
                {
                    self.pm = None;
                    match self.registry.restore_profile_from_backup(active.id, &src) {
                        Ok(pm) => {
                            self.pm = Some(pm);
                            self.pending_answer_save = None;
                            self.open_bubble_id = None;
                            self.physics.bubbles.clear();
                            self.active_modal = None;
                            self.refresh_all();
                            self.load_saved_layout();
                            self.show_toast(
                                "Базу відновлено з резервної копії",
                                ToastKind::Success,
                            );
                        }
                        Err(e) => {
                            self.pm = self.registry.open_active().ok();
                            self.show_toast(e.to_string(), ToastKind::Error);
                        }
                    }
                }
                Task::none()
            }
            Message::ExportPassportMarkdown => {
                self.flush_pending_answer_save();
                if let Some(pid) = self.open_bubble_id {
                    let default_name = self
                        .detail_passport
                        .as_ref()
                        .map(|p| format!("{}-passport.md", p.project.title.replace(' ', "_")))
                        .unwrap_or_else(|| "passport.md".into());
                    if let Some(dest) = FileDialog::new()
                        .set_file_name(&default_name)
                        .add_filter("Markdown", &["md"])
                        .save_file()
                        && let Some(pm) = self.pm.as_ref()
                    {
                        match pm.export_idea_passport_markdown(pid) {
                            Ok(md) => match std::fs::write(&dest, md) {
                                Ok(()) => self.show_toast(
                                    format!("Паспорт експортовано: {}", dest.display()),
                                    ToastKind::Success,
                                ),
                                Err(e) => self.show_toast(e.to_string(), ToastKind::Error),
                            },
                            Err(e) => self.show_toast(e.to_string(), ToastKind::Error),
                        }
                    }
                }
                Task::none()
            }
            Message::ExportStarterKit => {
                self.flush_pending_answer_save();
                if let Some(pid) = self.open_bubble_id
                    && let Some(dir) = FileDialog::new().pick_folder()
                    && let Some(pm) = self.pm.as_ref()
                {
                    match pm.write_idea_starter_kit_to_dir(pid, &dir) {
                        Ok(_) => self.show_toast(
                            format!("Збережено SPEC.md та TASKS.md у {}", dir.display()),
                            ToastKind::Success,
                        ),
                        Err(e) => self.show_toast(e.to_string(), ToastKind::Error),
                    }
                }
                Task::none()
            }
            Message::ExportAllMarkdown => {
                self.flush_pending_answer_save();
                self.menu_open = false;
                if let Some(dest) = FileDialog::new()
                    .set_file_name("ideas-space.md")
                    .add_filter("Markdown", &["md"])
                    .save_file()
                    && let Some(pm) = self.pm.as_ref()
                {
                    match pm.export_markdown() {
                        Ok(md) => match std::fs::write(&dest, md) {
                            Ok(()) => self.show_toast(
                                format!("Простір експортовано: {}", dest.display()),
                                ToastKind::Success,
                            ),
                            Err(e) => self.show_toast(e.to_string(), ToastKind::Error),
                        },
                        Err(e) => self.show_toast(e.to_string(), ToastKind::Error),
                    }
                }
                Task::none()
            }
            Message::ImportMarkdown => {
                self.menu_open = false;
                if let Some(src) = FileDialog::new()
                    .add_filter("Markdown", &["md", "txt"])
                    .pick_file()
                {
                    match std::fs::read_to_string(&src) {
                        Ok(content) => {
                            let res = self.pm.as_mut().map(|pm| pm.import_markdown(&content));
                            match res {
                                Some(Ok(rep)) => {
                                    self.refresh_all();
                                    self.show_toast(
                                        format!(
                                            "Імпортовано: {} ідей, {} кроків",
                                            rep.projects_created, rep.steps_created
                                        ),
                                        ToastKind::Success,
                                    );
                                }
                                Some(Err(e)) => self.show_toast(e.to_string(), ToastKind::Error),
                                None => {}
                            }
                        }
                        Err(e) => self.show_toast(e.to_string(), ToastKind::Error),
                    }
                }
                Task::none()
            }
            Message::ExportJsonSnapshot => {
                self.flush_pending_answer_save();
                self.menu_open = false;
                let default_name = format!("{}-snapshot-v2.json", self.active_profile_name);
                if let Some(dest) = FileDialog::new()
                    .set_file_name(&default_name)
                    .add_filter("JSON Snapshot", &["json"])
                    .save_file()
                    && let Some(pm) = self.pm.as_ref()
                {
                    match pm.export_json() {
                        Ok(json) => match std::fs::write(&dest, json) {
                            Ok(()) => self.show_toast(
                                format!("Повний JSON-знімок збережено: {}", dest.display()),
                                ToastKind::Success,
                            ),
                            Err(e) => self.show_toast(e.to_string(), ToastKind::Error),
                        },
                        Err(e) => self.show_toast(e.to_string(), ToastKind::Error),
                    }
                }
                Task::none()
            }
            Message::ImportJsonSnapshot => {
                self.flush_pending_answer_save();
                self.menu_open = false;
                if let Some(src) = FileDialog::new()
                    .add_filter("JSON Snapshot", &["json"])
                    .pick_file()
                {
                    match std::fs::read_to_string(&src) {
                        Ok(content) => {
                            let res = self.pm.as_mut().map(|pm| pm.import_json(&content));
                            match res {
                                Some(Ok(rep)) => {
                                    self.refresh_all();
                                    self.show_toast(
                                        format!(
                                            "Імпортовано з JSON: {} ідей ({} вже існували), {} кроків/вузлів",
                                            rep.ideas_imported,
                                            rep.ideas_skipped_existing,
                                            rep.nodes_imported,
                                        ),
                                        ToastKind::Success,
                                    );
                                }
                                Some(Err(e)) => self.show_toast(e.to_string(), ToastKind::Error),
                                None => {}
                            }
                        }
                        Err(e) => self.show_toast(e.to_string(), ToastKind::Error),
                    }
                }
                Task::none()
            }

            // --- Settings ---
            Message::OpenSettingsModal => {
                self.menu_open = false;
                self.active_modal = Some(Modal::Settings);
                Task::none()
            }
            Message::SelectFont(choice) => {
                self.ui_config.font_choice = choice;
                self.ui_config.save();
                Task::none()
            }

            Message::SelectLanguage(lang) => {
                self.ui_config.language = lang;
                self.ui_config.save();
                self.refresh_all();
                Task::none()
            }
            _ => Task::none(),
        }
    }
}
