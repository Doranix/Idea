use std::time::Instant;

use iced::keyboard;
use iced::widget::text_editor;
use iced::window::Direction;
use iced::{Point, Size};
use pm_core::{ContourBucket, ContourKind};
use uuid::Uuid;

use crate::design::fonts::FontChoice;
use crate::i18n::Language;
use crate::state::BubbleSection;

#[derive(Debug, Clone)]
pub enum Message {
    Noop,
    CloseOverlays,

    // Frameless window chrome
    TitlebarPressed,
    MinimizeWindow,
    ToggleMaximize,
    DragResize(Direction),
    CloseWindow,

    // 60 FPS animation tick & toast expiry
    FrameTick(Instant),

    // Keyboard shortcuts
    KeyboardEvent(keyboard::Event),

    // Floating Space Canvas interactions
    SpaceResized(Size),
    SpaceHoverChanged(Option<Uuid>),
    SpaceLeftPress(Point),
    SpaceCursorMove(Point),
    SpaceLeftRelease(Point),
    SpacePanPress(Point),
    SpacePanRelease,
    SpaceZoom(Point, f32),
    ResetCamera,
    FitAllBubbles,
    SetAspectFilter(Option<String>),

    // Spark capture (bottom-center floating capsule)
    SparkInputChanged(String),
    SubmitSpark,

    // Top-right search & Top-left menu
    ToggleMenu,
    ToggleSearch,
    SearchQueryChanged(String),
    ClearSearch,

    // Bubble inner world navigation (Combo 1+2: Focus Dialog Left + Live Passport Right)
    OpenBubble(Uuid),
    CloseBubble,
    SetBubbleSection(BubbleSection),
    ToggleShowAspectPicker,
    ToggleChronicleExpanded,

    // Aspect composition (1..3 aspects), Focus-mode dialog, Challenge Deck & LEGO Bricks
    ToggleProjectAspect(String),
    SetPrimaryAspect(String),
    FocusQuestion(String),
    FocusEditorAction(text_editor::Action),
    FocusNextQuestion,
    DrawChallengeCard(Option<String>),
    ToggleShowBricks,
    ApplyBrickContour(ContourKind, String),
    ApplyBrickDilemma(usize),
    ApplyBrickStep(String),

    // Local SQLite Aspect & Question Library editor
    OpenAspectLibraryModal,
    SelectLibraryAspect(String),
    LibAspectTitleChanged(String),
    LibAspectHintChanged(String),
    LibAspectAnchorChanged(String),
    LibAspectColorChanged(String),
    SaveLibraryAspect,
    StartNewLibraryAspect,
    DeleteCustomLibraryAspect(String),
    LibQuestionLabelChanged(String),
    LibQuestionPromptChanged(String),
    LibQuestionPlaceholderChanged(String),
    LibQuestionTierChanged(u8),
    AddLibraryQuestion,
    DeleteLibraryQuestion(String),

    // Analogue Dissection ("Розбір аналогів")
    AnalogueNameChanged(String),
    AnalogueTakeChanged(String),
    AnalogueRejectChanged(String),
    AnalogueEdgeChanged(String),
    SubmitAnalogue,
    DeleteAnalogue(Uuid),
    PromoteAnalogueToContour(Uuid, ContourKind, String),

    // Capability Contour (Вміє / Табу / Моя фішка)
    CapabilityDraftChanged(String),
    TabooDraftChanged(String),
    EdgeDraftChanged(String),
    SubmitContourItem(ContourKind),
    SetContourBucket(Uuid, ContourBucket),
    DeleteContourItem(Uuid),
    ConvertCapabilityToStep(Uuid),

    // Dilemma Laboratory ("А чи Б?")
    OpenCreateDilemmaModal,
    DilemmaQuestionChanged(String),
    DilemmaOptALabelChanged(String),
    DilemmaOptAProsChanged(String),
    DilemmaOptACostChanged(String),
    DilemmaOptBLabelChanged(String),
    DilemmaOptBProsChanged(String),
    DilemmaOptBCostChanged(String),
    DilemmaOptCLabelChanged(String),
    DilemmaOptCProsChanged(String),
    DilemmaOptCCostChanged(String),
    SubmitDilemma,
    OpenResolveDilemmaModal(Uuid, String, String),
    ResolveRationaleChanged(String),
    ConfirmResolveDilemma,
    ReopenDilemma(Uuid),
    DeleteDilemma(Uuid),

    // Active Evolution Turn, Goals/Steps Tree & Warm Solo-Companion Tools
    TurnTitleDraftChanged(String),
    TurnGoalDraftChanged(String),
    SaveTurnDetails,
    ResumeNoteDraftChanged(String),
    SaveResumeNote,
    SetFocusStep(Option<Uuid>),
    NewStepDraftChanged(String),
    SubmitTurnStep,
    NewMilestoneDraftChanged(String),
    SubmitTurnMilestone,
    StartAddSubstep(Uuid),
    SubstepDraftChanged(String),
    SubmitSubstep(Uuid),
    CancelAddSubstep,
    ToggleStepCompleted(Uuid, bool),
    DeleteStepDirect(Uuid),
    DeleteMilestoneDirect(Uuid),
    UndoLastStepDelete,

    // «Я застряг» Anti-Stuck Companion
    OpenStuckModal,
    StuckSelectStep(Uuid),
    StuckMicro1Changed(String),
    StuckMicro2Changed(String),
    StuckMicro3Changed(String),
    StuckSplitStepConfirm,
    StuckToDilemma,
    StuckSimplifyTurn,

    // «Ожило! → Виток N+1» Gentle Transition
    OpenCompleteTurnModal,
    CompleteTurnVersionChanged(String),
    CompleteTurnSummaryChanged(String),
    CompleteTurnCarryOverToggled(bool),
    NextTurnTitleChanged(String),
    NextTurnGoalChanged(String),
    ConfirmCompleteTurn,

    // Rename & Delete Idea
    OpenRenameModal,
    RenameTitleChanged(String),
    RenameDescChanged(String),
    SubmitRename,
    RequestDeleteIdea(Uuid),
    ConfirmDeleteIdea(Uuid),

    // Profiles, Backup, Settings, Markdown Export
    OpenProfilesModal,
    SwitchProfile(String),
    NewProfileNameChanged(String),
    CreateProfile,
    AttachProfileNameChanged(String),
    AttachExternalDb { copy_into_managed: bool },
    BackupActiveProfile,
    RestoreActiveProfile,
    ExportPassportMarkdown,
    ExportStarterKit,
    ExportAllMarkdown,
    ImportMarkdown,
    ExportJsonSnapshot,
    ImportJsonSnapshot,

    OpenSettingsModal,
    SelectFont(FontChoice),
    SelectLanguage(Language),
}
