//! Workbench rendering and keyboard editing. Filesystem work belongs to the session.
use crate::{
    preview::display_text,
    session::{Command, PreviewSpan, ScopePreset, SearchMode, SearchSession},
};
use crossterm::event::{Event, KeyCode, KeyEvent, KeyModifiers};
use ratatui::{
    Frame,
    layout::{Constraint, Direction, Layout, Rect},
    style::{Color, Modifier, Style},
    text::{Line, Span},
    widgets::{Block, BorderType, Borders, Clear, List, ListItem, ListState, Paragraph, Wrap},
};
use tui_input::{Input, InputRequest, backend::crossterm::to_input_request};
use unicode_segmentation::UnicodeSegmentation;
use unicode_width::{UnicodeWidthChar, UnicodeWidthStr};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Focus {
    Results,
    Query,
    Include,
    Exclude,
    Scope,
}
#[derive(Default)]
struct Field {
    input: Input,
}
impl Field {
    fn set(&mut self, text: String) {
        self.input = Input::new(text);
    }
    fn text(&self) -> &str {
        self.input.value()
    }
    fn cursor_byte(&self) -> usize {
        self.text()
            .char_indices()
            .nth(self.input.cursor())
            .map_or(self.text().len(), |(index, _)| index)
    }
    fn edit(&mut self, key: KeyEvent) -> bool {
        let request = match (key.code, key.modifiers) {
            (KeyCode::Char('w'), KeyModifiers::CONTROL) => return self.delete_previous_word(),
            (KeyCode::Char('d'), KeyModifiers::CONTROL) => Some(InputRequest::DeleteNextChar),
            _ => to_input_request(&Event::Key(key)),
        };
        request
            .and_then(|request| self.input.handle(request))
            .is_some_and(|changed| changed.value)
    }
    fn delete_previous_word(&mut self) -> bool {
        // The tty's Ctrl-W treats paths and punctuation as part of a word.
        // tui-input's word requests use Unicode word boundaries instead.
        let cursor = self.cursor_byte();
        let start = self.text()[..cursor]
            .trim_end()
            .trim_end_matches(|character: char| !character.is_whitespace())
            .len();
        if start == cursor {
            return false;
        }
        let mut text = self.text().to_owned();
        text.replace_range(start..cursor, "");
        let cursor = text[..start].chars().count();
        self.input = Input::new(text).with_cursor(cursor);
        true
    }
    fn visible(&self, width: usize) -> (String, usize) {
        let before = display_text(&self.text()[..self.cursor_byte()]);
        let mut skip = before.width().saturating_sub(width.saturating_sub(1));
        let mut visible = String::new();
        let mut removed = 0;
        let displayed = Span::raw(display_text(self.text()));
        for grapheme in displayed.styled_graphemes(Style::default()) {
            let cells = grapheme.symbol.width();
            if skip > 0 {
                skip = skip.saturating_sub(cells);
                removed += cells;
            } else {
                visible.push_str(grapheme.symbol);
            }
        }
        (
            visible,
            before
                .width()
                .saturating_sub(removed)
                .min(width.saturating_sub(1)),
        )
    }
}

struct Theme {
    no_color: bool,
    base: Style,
    dim: Style,
    accent: Style,
    selected: Style,
    error: Style,
    files: Style,
    directories: Style,
    contents: Style,
    surface: Style,
}
impl Theme {
    fn new() -> Self {
        if std::env::var_os("NO_COLOR").is_some() {
            Self {
                no_color: true,
                base: Style::default(),
                dim: Style::default(),
                accent: Style::default().add_modifier(Modifier::BOLD),
                selected: Style::default().add_modifier(Modifier::REVERSED),
                error: Style::default().add_modifier(Modifier::BOLD),
                files: Style::default().add_modifier(Modifier::BOLD),
                directories: Style::default().add_modifier(Modifier::BOLD),
                contents: Style::default().add_modifier(Modifier::BOLD),
                surface: Style::default(),
            }
        } else {
            let base = Style::default()
                .bg(Color::Rgb(30, 30, 46))
                .fg(Color::Rgb(205, 214, 244));
            Self {
                no_color: false,
                base,
                dim: base.fg(Color::Rgb(166, 173, 200)),
                accent: base
                    .fg(Color::Rgb(180, 190, 254))
                    .add_modifier(Modifier::BOLD),
                selected: base
                    .bg(Color::Rgb(49, 50, 68))
                    .fg(Color::Rgb(180, 190, 254)),
                error: base.fg(Color::Rgb(243, 139, 168)),
                files: base.fg(Color::Rgb(166, 227, 161)),
                directories: base.fg(Color::Rgb(137, 180, 250)),
                contents: base.fg(Color::Rgb(250, 179, 135)),
                surface: base.bg(Color::Rgb(36, 38, 58)),
            }
        }
    }
    fn mode(&self, mode: SearchMode) -> Style {
        match mode {
            SearchMode::Files => self.files,
            SearchMode::Directories => self.directories,
            SearchMode::Contents => self.contents,
        }
    }
    fn badge(&self, style: Style) -> Style {
        style.add_modifier(Modifier::BOLD | Modifier::REVERSED)
    }
}

#[derive(Clone, Copy)]
enum Shortcut {
    Files,
    Directories,
    Contents,
    Regex,
    Scope,
    Parent,
    Back,
    Forward,
    Hidden,
    Ignored,
    Pane,
    Copy,
    Help,
    Quit,
    Query,
}
impl Shortcut {
    const ALL: [(char, Self); 15] = [
        ('f', Self::Files),
        ('d', Self::Directories),
        ('c', Self::Contents),
        ('r', Self::Regex),
        ('h', Self::Hidden),
        ('i', Self::Ignored),
        ('s', Self::Scope),
        ('u', Self::Parent),
        ('b', Self::Back),
        ('n', Self::Forward),
        ('p', Self::Pane),
        ('y', Self::Copy),
        ('?', Self::Help),
        ('/', Self::Query),
        ('q', Self::Quit),
    ];

    fn label(self) -> &'static str {
        match self {
            Self::Files => "Files",
            Self::Directories => "Directories",
            Self::Contents => "Contents",
            Self::Regex => "Content regex",
            Self::Scope => "Project / CWD",
            Self::Parent => "Parent directory",
            Self::Back => "Previous scope & search",
            Self::Forward => "Forward scope",
            Self::Hidden => "Hidden paths",
            Self::Ignored => "Ignored paths",
            Self::Pane => "Results / Preview",
            Self::Copy => "Copy menu",
            Self::Help => "Help & full feedback",
            Self::Quit => "Quit",
            Self::Query => "Edit Query",
        }
    }
}

pub struct Workbench {
    focus: Focus,
    query: Field,
    include: Field,
    exclude: Field,
    scope: Field,
    help: bool,
    leader: bool,
    copy_menu: bool,
    help_scroll: usize,
    help_max_scroll: usize,
    preview_pane: bool,
    theme: Theme,
    observed_scope: std::path::PathBuf,
    applying_scope: Option<u64>,
}
impl Workbench {
    pub fn new(session: &SearchSession) -> Self {
        let mut ui = Self {
            focus: Focus::Results,
            query: Field::default(),
            include: Field::default(),
            exclude: Field::default(),
            scope: Field::default(),
            help: false,
            leader: false,
            copy_menu: false,
            help_scroll: 0,
            help_max_scroll: 0,
            preview_pane: false,
            theme: Theme::new(),
            observed_scope: session.state().settings.scope.clone(),
            applying_scope: None,
        };
        ui.sync(session);
        ui
    }
    fn is_editing(&self) -> bool {
        self.focus != Focus::Results
    }
    fn cycle_mode(&self, session: &mut SearchSession, reverse: bool) {
        let next = match (session.state().settings.mode, reverse) {
            (SearchMode::Files, false) | (SearchMode::Contents, true) => SearchMode::Directories,
            (SearchMode::Directories, false) | (SearchMode::Files, true) => SearchMode::Contents,
            (SearchMode::Contents, false) | (SearchMode::Directories, true) => SearchMode::Files,
        };
        session.command(Command::SetMode(next));
    }
    fn sync(&mut self, session: &SearchSession) {
        self.query.set(session.state().settings.query.clone());
        self.include.set(session.state().settings.include.clone());
        self.exclude.set(session.state().settings.exclude.clone());
        self.scope.set(
            session
                .state()
                .settings
                .scope
                .to_string_lossy()
                .into_owned(),
        );
    }
    pub fn observe(&mut self, session: &SearchSession) {
        if let Some(generation) = self.applying_scope
            && !session.state().scope_loading
        {
            if session.state().generation > generation {
                self.sync(session);
                self.focus = Focus::Results;
            }
            self.applying_scope = None;
        }
        if self.observed_scope != session.state().settings.scope {
            self.sync(session);
            self.observed_scope = session.state().settings.scope.clone();
        } else {
            if self.query.text() != session.state().settings.query {
                self.query.set(session.state().settings.query.clone());
            }
            if self.include.text() != session.state().settings.include {
                self.include.set(session.state().settings.include.clone());
            }
            if self.exclude.text() != session.state().settings.exclude {
                self.exclude.set(session.state().settings.exclude.clone());
            }
        }
        if self.copy_menu && session.state().selected().is_none() {
            self.copy_menu = false;
        }
    }
    fn open_copy_menu(&mut self, session: &mut SearchSession) {
        if session.state().selected().is_some() {
            self.copy_menu = true;
        } else {
            session.command(Command::CopyPath);
        }
    }
    pub fn resize(&self, session: &mut SearchSession, height: u16) {
        // Header/settings: 7 rows; footer: 3; preview border/status: 3.
        session.command(Command::SetPreviewRows(usize::from(
            height.saturating_sub(13),
        )));
    }
    /// Return true only when the user requests exit.
    pub fn key(&mut self, session: &mut SearchSession, key: KeyEvent) -> bool {
        // Alt combinations belong to the user's terminal and window manager.
        if key.modifiers.contains(KeyModifiers::ALT) {
            return false;
        }
        if key.code == KeyCode::Char('c') && key.modifiers.contains(KeyModifiers::CONTROL) {
            return true;
        }
        if self.help {
            match key.code {
                KeyCode::Esc => self.help = false,
                KeyCode::PageDown | KeyCode::Down => {
                    self.help_scroll = (self.help_scroll + 10).min(self.help_max_scroll)
                }
                KeyCode::PageUp | KeyCode::Up => {
                    self.help_scroll = self.help_scroll.saturating_sub(10)
                }
                KeyCode::Home => self.help_scroll = 0,
                KeyCode::End => self.help_scroll = self.help_max_scroll,
                _ => {}
            }
            return false;
        }
        if self.copy_menu {
            match key.code {
                KeyCode::Esc => self.copy_menu = false,
                KeyCode::Enter => {
                    self.copy_menu = false;
                    session.command(Command::CopyPath);
                }
                KeyCode::Char('y') if key.modifiers.contains(KeyModifiers::CONTROL) => {
                    self.copy_menu = false;
                    session.command(Command::CopyPath);
                }
                KeyCode::Char('p')
                    if !key
                        .modifiers
                        .intersects(KeyModifiers::CONTROL | KeyModifiers::ALT) =>
                {
                    self.copy_menu = false;
                    session.command(Command::CopyPath);
                }
                KeyCode::Char('l')
                    if !key
                        .modifiers
                        .intersects(KeyModifiers::CONTROL | KeyModifiers::ALT)
                        && session.state().settings.mode == SearchMode::Contents =>
                {
                    self.copy_menu = false;
                    session.command(Command::CopyLocation);
                }
                KeyCode::Char('d')
                    if !key
                        .modifiers
                        .intersects(KeyModifiers::CONTROL | KeyModifiers::ALT) =>
                {
                    self.copy_menu = false;
                    session.command(Command::CopyDirectory);
                }
                _ => {}
            }
            return false;
        }
        if self.leader {
            if key.code == KeyCode::Esc {
                self.leader = false;
            } else if let KeyCode::Char(character) = key.code
                && !key
                    .modifiers
                    .intersects(KeyModifiers::CONTROL | KeyModifiers::ALT)
                && let Some((_, shortcut)) = Shortcut::ALL.iter().find(|(key, _)| *key == character)
            {
                self.leader = false;
                match shortcut {
                    Shortcut::Files => {
                        session.command(Command::SetMode(SearchMode::Files));
                        self.focus = Focus::Query;
                    }
                    Shortcut::Directories => {
                        session.command(Command::SetMode(SearchMode::Directories));
                        self.focus = Focus::Results;
                    }
                    Shortcut::Contents => {
                        session.command(Command::SetMode(SearchMode::Contents));
                        self.focus = Focus::Query;
                    }
                    Shortcut::Regex => session.command(Command::ToggleRegex),
                    Shortcut::Scope => {
                        session.command(Command::ToggleScope);
                        self.sync(session);
                    }
                    Shortcut::Parent => session.command(Command::Parent),
                    Shortcut::Back => {
                        session.command(Command::Back);
                        self.sync(session);
                    }
                    Shortcut::Forward => {
                        session.command(Command::Forward);
                        self.sync(session);
                    }
                    Shortcut::Hidden => session.command(Command::ToggleHidden),
                    Shortcut::Ignored => session.command(Command::ToggleIgnored),
                    Shortcut::Pane => self.preview_pane = !self.preview_pane,
                    Shortcut::Copy => self.open_copy_menu(session),
                    Shortcut::Help => {
                        self.help = true;
                        self.help_scroll = 0;
                    }
                    Shortcut::Quit => return true,
                    Shortcut::Query => self.focus = Focus::Query,
                }
            }
            return false;
        }
        match key.code {
            KeyCode::Esc => self.focus = Focus::Results,
            KeyCode::F(1) => session.command(Command::SetMode(SearchMode::Files)),
            KeyCode::F(2) => session.command(Command::SetMode(SearchMode::Directories)),
            KeyCode::F(3) => session.command(Command::SetMode(SearchMode::Contents)),
            KeyCode::Tab | KeyCode::BackTab => {
                let reverse =
                    key.code == KeyCode::BackTab || key.modifiers.contains(KeyModifiers::SHIFT);
                self.cycle_mode(session, reverse);
            }
            KeyCode::Char('f') if key.modifiers.contains(KeyModifiers::CONTROL) => {
                self.focus = Focus::Query;
            }
            KeyCode::Char('l') if key.modifiers.contains(KeyModifiers::CONTROL) => {
                self.focus = Focus::Scope;
            }
            KeyCode::Char('r') if key.modifiers.contains(KeyModifiers::CONTROL) => {
                session.command(Command::ToggleRegex);
            }
            KeyCode::Char('y') if key.modifiers.contains(KeyModifiers::CONTROL) => {
                self.open_copy_menu(session)
            }
            KeyCode::Char('g') if key.modifiers.contains(KeyModifiers::CONTROL) => {
                session.command(Command::ChangeDirectory)
            }
            KeyCode::Char('p') if key.modifiers.contains(KeyModifiers::CONTROL) => {
                session.command(Command::MoveSelection(-1))
            }
            KeyCode::Char('n') if key.modifiers.contains(KeyModifiers::CONTROL) => {
                session.command(Command::MoveSelection(1))
            }
            KeyCode::PageUp => session.command(Command::PagePreview(-1)),
            KeyCode::PageDown => session.command(Command::PagePreview(1)),
            KeyCode::Enter if self.focus == Focus::Scope => {
                self.applying_scope = Some(session.state().generation);
                session.command(Command::ApplyScope(self.scope.text().into()));
            }
            KeyCode::Enter => session.command(Command::OpenSelected),
            _ if self.focus == Focus::Results => match key.code {
                KeyCode::Up if key.modifiers.is_empty() => {
                    session.command(Command::MoveSelection(-1))
                }
                KeyCode::Down if key.modifiers.is_empty() => {
                    session.command(Command::MoveSelection(1))
                }
                KeyCode::Left if key.modifiers.is_empty() => session.command(Command::Parent),
                KeyCode::Right if key.modifiers.is_empty() => {
                    session.command(Command::BrowseSelected)
                }
                KeyCode::Backspace
                    if !key
                        .modifiers
                        .intersects(KeyModifiers::CONTROL | KeyModifiers::ALT) =>
                {
                    session.command(Command::Back);
                    self.sync(session);
                }
                KeyCode::Char(' ')
                    if !key
                        .modifiers
                        .intersects(KeyModifiers::CONTROL | KeyModifiers::ALT) =>
                {
                    self.leader = true;
                }
                KeyCode::Char(character)
                    if !key
                        .modifiers
                        .intersects(KeyModifiers::CONTROL | KeyModifiers::ALT) =>
                {
                    match character {
                        'j' => session.command(Command::MoveSelection(1)),
                        'k' => session.command(Command::MoveSelection(-1)),
                        'h' | 'H' => session.command(Command::Parent),
                        'l' => session.command(Command::BrowseSelected),
                        'u' | '[' => {
                            session.command(Command::Back);
                            self.sync(session);
                        }
                        ']' => {
                            session.command(Command::Forward);
                            self.sync(session);
                        }
                        'f' => {
                            session.command(Command::SetMode(SearchMode::Files));
                            self.focus = Focus::Query;
                        }
                        'c' => {
                            session.command(Command::SetMode(SearchMode::Contents));
                            self.focus = Focus::Query;
                        }
                        'd' => session.command(Command::SetMode(SearchMode::Directories)),
                        '/' => self.focus = Focus::Query,
                        'i' | '+' => self.focus = Focus::Include,
                        'x' | '-' => self.focus = Focus::Exclude,
                        'y' => self.open_copy_menu(session),
                        '?' => {
                            self.help = true;
                            self.help_scroll = 0;
                        }
                        'q' => return true,
                        _ => {}
                    }
                }
                _ => {}
            },
            KeyCode::Down if key.modifiers.is_empty() => {
                self.focus = match self.focus {
                    Focus::Query => Focus::Include,
                    Focus::Include => Focus::Exclude,
                    Focus::Exclude | Focus::Scope | Focus::Results => Focus::Results,
                };
            }
            KeyCode::Up if key.modifiers.is_empty() => {
                self.focus = match self.focus {
                    Focus::Exclude => Focus::Include,
                    Focus::Include => Focus::Query,
                    Focus::Query | Focus::Scope | Focus::Results => self.focus,
                };
            }
            _ => self.edit_field(session, key),
        }
        false
    }
    fn edit_field(&mut self, session: &mut SearchSession, key: KeyEvent) {
        let field = match self.focus {
            Focus::Results => return,
            Focus::Query => &mut self.query,
            Focus::Include => &mut self.include,
            Focus::Exclude => &mut self.exclude,
            Focus::Scope => &mut self.scope,
        };
        if field.edit(key) {
            match self.focus {
                Focus::Query => session.command(Command::SetQuery(self.query.text().to_owned())),
                Focus::Include => {
                    session.command(Command::SetInclude(self.include.text().to_owned()))
                }
                Focus::Exclude => {
                    session.command(Command::SetExclude(self.exclude.text().to_owned()))
                }
                Focus::Results | Focus::Scope => {}
            }
        }
    }
    pub fn draw(&mut self, frame: &mut Frame, session: &SearchSession) {
        let area = frame.area();
        let state = session.state();
        frame.render_widget(Block::default().style(self.theme.base), area);
        if area.width < 70 || area.height < 18 {
            frame.render_widget(
                Paragraph::new(if self.help {
                    "Keyboard help · Esc close · Ctrl-C quit\nNAV (default): ↑/↓ j/k select · ←/h parent · →/l enter dir\nBackspace/u/[ Back · ] Forward · d Directories · y Copy\nf Files (edit) · c Contents (edit) · / Query · + Path+ · - Path-\nSpace shortcuts · ? Help · q / Ctrl-C quit\nEDIT: type normally · ↓/↑ field or Results · Esc NAV\nTab/Shift-Tab or F1-F3: switch Files/Dirs/Contents anywhere\nCtrl-R Regex · Ctrl-F Query · Ctrl-L Scope · Ctrl-P/N select\nEdit: Ctrl-W word · Ctrl-U clear · Ctrl-K end · Ctrl-A/E home/end\nEnter browse/editor · Ctrl-G cd & exit\nCtrl-Y / y: Copy menu (p Path, l Path:line, d Dir)\nPageUp/PageDown preview"
                } else if self.is_editing() {
                    "dirpick · Resize terminal to at least 70×18\nEDIT · Type normally · ↓/↑ Field · Esc Navigate · Ctrl-C quit"
                } else {
                    "dirpick · Resize terminal to at least 70×18\nNAV · Arrows/hjkl Browse · f File · c Text · d Dir · Space Keys\nq / Ctrl-C quit · Space ? Help"
                })
                .wrap(Wrap { trim: false })
                .style(self.theme.accent),
                area,
            );
            if self.leader {
                self.guide(frame, area, session);
            }
            if self.copy_menu {
                self.copy_popup(frame, area, session);
            }
            return;
        }
        let vertical = Layout::default()
            .direction(Direction::Vertical)
            .constraints([
                Constraint::Length(1),
                Constraint::Length(6),
                Constraint::Min(5),
                Constraint::Length(3),
            ])
            .split(area);
        let header =
            Layout::horizontal([Constraint::Min(0), Constraint::Length(17)]).split(vertical[0]);
        let mut modes = vec![Span::styled(" dirpick │ ", self.theme.accent)];
        for (mode, label) in [
            (SearchMode::Files, "f Files"),
            (SearchMode::Directories, "d Directories"),
            (SearchMode::Contents, "c Contents"),
        ] {
            let style = self.theme.mode(mode);
            modes.push(if state.settings.mode == mode {
                Span::styled(format!("[{label}]"), self.theme.badge(style))
            } else {
                Span::styled(format!(" {label} "), style)
            });
            modes.push(Span::raw(" "));
        }
        modes.push(Span::styled("Tab", self.theme.dim));
        frame.render_widget(Paragraph::new(Line::from(modes)), header[0]);
        frame.render_widget(
            Paragraph::new(if self.is_editing() {
                " Esc Navigate    "
            } else {
                " Space Shortcuts "
            })
            .style(self.theme.badge(self.theme.accent)),
            header[1],
        );
        let controls = Layout::default()
            .constraints([Constraint::Percentage(50), Constraint::Percentage(50)])
            .direction(Direction::Horizontal)
            .split(vertical[1]);
        let search_inner = controls[0].inner(ratatui::layout::Margin::new(1, 1));
        let (search_title, subtitle, query_label, query_placeholder, include_hint, exclude_hint) =
            match state.settings.mode {
                SearchMode::Files => (
                    " Files · fuzzy + path regex ",
                    if state.settings.regex {
                        "Path fuzzy · Regex:on (Contents)"
                    } else {
                        "Path fuzzy · Regex:off (Contents)"
                    },
                    "File  ",
                    "fuzzy file path",
                    r"path regex, e.g. \.rs$",
                    "skip path, e.g. test",
                ),
                SearchMode::Directories => (
                    " Dirs · fuzzy + path regex ",
                    if state.settings.regex {
                        "Path fuzzy · Regex:on (Contents)"
                    } else {
                        "Path fuzzy · Regex:off (Contents)"
                    },
                    "Dir   ",
                    "fuzzy directory path",
                    "path regex, e.g. ^src",
                    "skip path, e.g. target",
                ),
                SearchMode::Contents => (
                    " Contents · text + path regex ",
                    if state.settings.regex {
                        "Text: regex · Regex:on"
                    } else {
                        "Text: literal · Regex:off"
                    },
                    "Text  ",
                    if state.settings.regex {
                        "regex text in files"
                    } else {
                        "literal text in files"
                    },
                    r"path regex, e.g. \.rs$",
                    "skip path, e.g. test",
                ),
            };
        frame.render_widget(
            Block::default()
                .borders(Borders::ALL)
                .border_type(BorderType::Rounded)
                .title(search_title)
                .border_style(
                    if matches!(self.focus, Focus::Query | Focus::Include | Focus::Exclude) {
                        self.theme.mode(state.settings.mode)
                    } else {
                        self.theme.dim
                    },
                ),
            controls[0],
        );
        frame.render_widget(
            Paragraph::new(vec![
                Line::from(Span::styled(subtitle, self.theme.mode(state.settings.mode))),
                Line::raw(""),
            ])
            .style(self.theme.dim),
            search_inner,
        );
        let query_area = Rect::new(search_inner.x, search_inner.y + 1, search_inner.width, 1);
        self.field(
            frame,
            query_area,
            query_label,
            query_placeholder,
            &self.query,
            self.focus == Focus::Query,
            state.query_error.is_some(),
        );
        self.field(
            frame,
            Rect::new(search_inner.x, search_inner.y + 2, search_inner.width, 1),
            "Path +",
            include_hint,
            &self.include,
            self.focus == Focus::Include,
            state.include_error.is_some(),
        );
        self.field(
            frame,
            Rect::new(search_inner.x, search_inner.y + 3, search_inner.width, 1),
            "Path -",
            exclude_hint,
            &self.exclude,
            self.focus == Focus::Exclude,
            state.exclude_error.is_some(),
        );
        frame.render_widget(
            Block::default()
                .borders(Borders::ALL)
                .border_type(BorderType::Rounded)
                .title(" Search scope ")
                .border_style(if self.focus == Focus::Scope {
                    self.theme.directories
                } else {
                    self.theme.dim
                }),
            controls[1],
        );
        let scope_inner = controls[1].inner(ratatui::layout::Margin::new(1, 1));
        self.field(
            frame,
            Rect::new(scope_inner.x, scope_inner.y, scope_inner.width, 1),
            "Scope",
            "directory path",
            &self.scope,
            self.focus == Focus::Scope,
            false,
        );
        let preset = match state.preset {
            ScopePreset::Project => "[Project]  CWD",
            ScopePreset::Cwd => "Project  [CWD]",
            ScopePreset::Custom => "Project  CWD  [Custom]",
        };
        let fallback = if state.project_fallback {
            " · CWD fallback"
        } else {
            ""
        };
        frame.render_widget(
            Paragraph::new(vec![
                Line::from(Span::styled(
                    format!("s {preset}{fallback}"),
                    self.theme.directories,
                )),
                Line::from(vec![
                    Span::styled(
                        format!(
                            "h Hidden:{}",
                            if state.settings.hidden { "on" } else { "off" }
                        ),
                        if state.settings.hidden {
                            self.theme.files
                        } else {
                            self.theme.dim
                        },
                    ),
                    Span::styled(
                        format!(
                            "  i Ignored:{}",
                            if state.settings.ignored { "on" } else { "off" }
                        ),
                        if state.settings.ignored {
                            self.theme.contents
                        } else {
                            self.theme.dim
                        },
                    ),
                ]),
                Line::raw(format!(
                    "Launch CWD: {}",
                    display_text(&state.launch_cwd.to_string_lossy())
                )),
            ])
            .style(self.theme.dim),
            Rect::new(scope_inner.x, scope_inner.y + 1, scope_inner.width, 3),
        );
        if area.width >= 100 {
            let panes = Layout::default()
                .direction(Direction::Horizontal)
                .constraints([Constraint::Percentage(48), Constraint::Percentage(52)])
                .split(vertical[2]);
            self.results(frame, panes[0], session);
            self.preview(frame, panes[1], session);
        } else if self.preview_pane {
            self.preview(frame, vertical[2], session);
        } else {
            self.results(frame, vertical[2], session);
        }
        let invalid_filters = state.query_error.is_some()
            || state.include_error.is_some()
            || state.exclude_error.is_some();
        let details_hint = if self.is_editing() {
            "Esc Space ?"
        } else {
            "Space ?"
        };
        let status = if state.query_error.is_some() {
            format!("Invalid content regex · {details_hint} details")
        } else if state.include_error.is_some() {
            format!("Invalid Path + regex · {details_hint} details")
        } else if state.exclude_error.is_some() {
            format!("Invalid Path - regex · {details_hint} details")
        } else if state.scope_loading {
            "Validating scope… current search retained".into()
        } else if state.scanning {
            format!(
                "Scanning… {} visited · {} retained",
                state.visited,
                state.results.len()
            )
        } else {
            format!(
                "{}{}{} {} · {} visited · {} errors · {} skipped",
                if state.entry_limit {
                    "PARTIAL: entry limit · "
                } else {
                    ""
                },
                if state.result_limit {
                    "PARTIAL: result limit · "
                } else {
                    ""
                },
                state.results.len(),
                match state.settings.mode {
                    SearchMode::Files => "files",
                    SearchMode::Directories => "directories",
                    SearchMode::Contents => "matching lines",
                },
                state.visited,
                state.errors,
                state.skipped,
            )
        };
        let detail = if !state.message.is_empty() {
            state.message.as_str()
        } else if let Some(error) = state
            .query_error
            .as_ref()
            .or(state.include_error.as_ref())
            .or(state.exclude_error.as_ref())
            .or(state.scan_error.as_ref())
        {
            error
        } else if self.focus == Focus::Scope {
            "Enter Apply Scope · ↓/Esc Navigate · Ctrl-U Clear"
        } else if self.is_editing() {
            "↓/↑ Field/Results · Tab/F1-3 Mode · Ctrl-N/P Select · Esc Nav"
        } else {
            "←/→ Dir · Backspace/u Back · ] Fwd · + Path+ · - Path- · y Copy"
        };
        let mut detail = display_text(detail);
        if detail.width() > usize::from(vertical[3].width) {
            let suffix = format!("… {details_hint} details");
            let available = usize::from(vertical[3].width).saturating_sub(suffix.width());
            let mut cells = 0;
            detail = detail
                .chars()
                .take_while(|character| {
                    cells += character.width().unwrap_or(0);
                    cells <= available
                })
                .collect::<String>();
            detail.push_str(&suffix);
        }
        // Reserve one row each for completion/limits, action feedback, and help.
        // Long errors remain inspectable in help without displacing these rows.
        let enter_label = if self.focus == Focus::Scope {
            "Apply Scope"
        } else if state.settings.mode == SearchMode::Directories {
            "Browse"
        } else {
            "Editor"
        };
        let lines = vec![
            Line::from(Span::styled(
                status.clone(),
                if invalid_filters || state.errors > 0 || state.entry_limit || state.result_limit {
                    self.theme.error
                } else {
                    self.theme.files
                },
            )),
            Line::raw(detail),
            if !self.is_editing() {
                Line::from(vec![
                    Span::styled(" NAV ", self.theme.badge(self.theme.directories)),
                    Span::styled(" f ", self.theme.files),
                    Span::raw("File "),
                    Span::styled("d ", self.theme.directories),
                    Span::raw("Dir "),
                    Span::styled("c ", self.theme.contents),
                    Span::raw("Text "),
                    Span::styled("/ ", self.theme.files),
                    Span::raw("Edit "),
                    Span::styled("Enter ", self.theme.files),
                    Span::raw(format!("{enter_label} ")),
                    Span::styled("Space ", self.theme.accent),
                    Span::raw("Keys "),
                    Span::styled("q ", self.theme.contents),
                    Span::raw("Quit"),
                ])
            } else {
                Line::from(vec![
                    Span::styled(" EDIT ", self.theme.badge(self.theme.files)),
                    Span::raw(" Type  "),
                    Span::styled("↓/↑ ", self.theme.directories),
                    Span::raw("Field  "),
                    Span::styled("Tab ", self.theme.contents),
                    Span::raw("Mode  "),
                    Span::styled("Esc ", self.theme.directories),
                    Span::raw("Nav  "),
                    Span::styled("Enter ", self.theme.files),
                    Span::raw(enter_label),
                ])
            },
        ];
        frame.render_widget(Paragraph::new(lines).style(self.theme.dim), vertical[3]);
        if self.help {
            let popup = Rect::new(
                area.x + 4,
                area.y + 3,
                area.width - 8,
                (area.height - 3).min(15),
            );
            frame.render_widget(Clear, popup);
            let mut feedback = vec![status];
            for message in [
                Some(&state.message),
                state.query_error.as_ref(),
                state.include_error.as_ref(),
                state.exclude_error.as_ref(),
                state.scan_error.as_ref(),
            ]
            .into_iter()
            .flatten()
            {
                if !message.is_empty() {
                    feedback.push(display_text(message));
                }
            }
            let help = format!(
                "Esc close help · Ctrl-C quit · PgUp/Dn scroll\nNAV (default): ↑/↓ or j/k select · ←/h parent · →/l enter dir\nBackspace / u / [: Back · ]: Forward · y: Copy menu · q: quit\nf: Files + edit · c: Contents + edit · d: Directories (yazi browse)\n/: edit Query · +/i: edit Path + · -/x: edit Path - · ?: help\nSpace: shortcut guide in NAV\nEDIT: type normally, including spaces · Esc returns to NAV\n↓ / ↑ in EDIT: move between Query, Path +, Path -, and Results\nTab / Shift-Tab or F1 / F2 / F3: switch Files/Directories/Contents anywhere\nCtrl-R: toggle content Regex · Ctrl-F / Ctrl-L: edit Query / Scope\nCtrl-P / Ctrl-N: select result anywhere without leaving EDIT\nSpace s: Project / launch CWD · Space h / i: Hidden / Ignored\nSpace p: Results/Preview below 100 columns · Space b / n: Back / Forward\nEdit: Ctrl-W word · Ctrl-U clear · Ctrl-K end · Ctrl-A/E start/end\nCtrl-B left · Ctrl-H/D delete · Ctrl-Left/Right words · Ctrl-Delete word\nPageUp/PageDown preview\nCtrl-Y (or y in NAV): Copy menu (p Path, l Path:line, d Directory) via OSC 52\nPath + / Path -: relative path regex filters in all modes, smart case\nEnter in Scope: apply path · Enter in Results: browse dir / open editor\nCtrl-G: cd & exit\n\nCurrent feedback (Home/End jump):\n{}",
                feedback.join("\n")
            );
            let mut lines = Vec::new();
            let width = usize::from(popup.width.saturating_sub(2));
            for line in help.lines() {
                let (mut text, mut cells) = (String::new(), 0);
                for word in line.split_inclusive(' ') {
                    if cells > 0 && word.width() <= width && cells + word.width() > width {
                        lines.push(Line::raw(std::mem::take(&mut text)));
                        cells = 0;
                    }
                    let word = Span::raw(word);
                    for grapheme in word.styled_graphemes(Style::default()) {
                        let next = grapheme.symbol.width();
                        if cells + next > width {
                            lines.push(Line::raw(std::mem::take(&mut text)));
                            cells = 0;
                        }
                        text.push_str(grapheme.symbol);
                        cells += next;
                    }
                }
                lines.push(Line::raw(text));
            }
            self.help_max_scroll = lines
                .len()
                .saturating_sub(usize::from(popup.height.saturating_sub(2)));
            self.help_scroll = self.help_scroll.min(self.help_max_scroll);
            let help = Paragraph::new(lines);
            frame.render_widget(
                help.scroll((self.help_scroll as u16, 0))
                    .block(
                        Block::default()
                            .borders(Borders::ALL)
                            .border_type(BorderType::Rounded)
                            .border_style(self.theme.accent)
                            .title(" Keyboard help · PgUp/Dn details "),
                    )
                    .style(self.theme.base),
                popup,
            );
        }
        if self.leader {
            self.guide(frame, area, session);
        }
        if self.copy_menu {
            self.copy_popup(frame, area, session);
        }
    }
    fn copy_popup(&self, frame: &mut Frame, area: Rect, session: &SearchSession) {
        let Some(row) = session.state().selected() else {
            return;
        };
        let Some(dir) = session.state().copy_directory() else {
            return;
        };
        let width = area.width.saturating_sub(2).min(78);
        let height = 5u16.min(area.height);
        let popup = Rect::new(
            area.right().saturating_sub(width + 1).max(area.x),
            area.bottom().saturating_sub(height + 1).max(area.y),
            width,
            height,
        );
        frame.render_widget(Clear, popup);
        let block = Block::default()
            .borders(Borders::ALL)
            .border_type(BorderType::Rounded)
            .border_style(self.theme.accent)
            .style(self.theme.surface)
            .title(" Ctrl-Y → Copy via OSC 52 ")
            .title_bottom(" Enter / Ctrl-Y Path · Esc cancel ");
        let inner = block.inner(popup);
        frame.render_widget(block, popup);
        let value_width = usize::from(inner.width).saturating_sub(17);
        let raw_path = display_text(&row.path.to_string_lossy());
        let raw_dir = display_text(&dir.to_string_lossy());
        let path_style = if session.state().settings.mode == SearchMode::Directories {
            self.theme.directories
        } else {
            self.theme.files
        };
        let disabled_style = if self.theme.no_color {
            Style::default().add_modifier(Modifier::DIM)
        } else {
            self.theme.dim
        };
        let location_line = if session.state().settings.mode == SearchMode::Contents {
            let location = format!("{raw_path}:{}", row.line);
            Line::from(vec![
                Span::styled("  l  ", self.theme.badge(self.theme.contents)),
                Span::styled(" Path:line  ", self.theme.contents),
                Span::styled(tail_text(&location, value_width), self.theme.contents),
            ])
        } else {
            Line::from(vec![
                Span::styled("  l  ", disabled_style),
                Span::styled(" Path:line  ", disabled_style),
                Span::styled(
                    clip_width("Contents mode only", value_width),
                    disabled_style,
                ),
            ])
        };
        let lines = vec![
            Line::from(vec![
                Span::styled("  p  ", self.theme.badge(path_style)),
                Span::styled(" Path       ", path_style),
                Span::styled(tail_text(&raw_path, value_width), path_style),
            ]),
            location_line,
            Line::from(vec![
                Span::styled("  d  ", self.theme.badge(self.theme.directories)),
                Span::styled(" Directory  ", self.theme.directories),
                Span::styled(tail_text(&raw_dir, value_width), self.theme.directories),
            ]),
        ];
        frame.render_widget(Paragraph::new(lines).style(self.theme.surface), inner);
    }
    fn guide(&self, frame: &mut Frame, area: Rect, session: &SearchSession) {
        let width = area.width.saturating_sub(2).min(78);
        let columns = if width >= 56 { 2 } else { 1 };
        let rows = Shortcut::ALL.len().div_ceil(columns);
        let height = (rows as u16 + 4).min(area.height);
        let popup = Rect::new(
            area.right().saturating_sub(width + 1).max(area.x),
            area.bottom().saturating_sub(height + 1).max(area.y),
            width,
            height,
        );
        frame.render_widget(Clear, popup);
        let block = Block::default()
            .borders(Borders::ALL)
            .border_type(BorderType::Rounded)
            .border_style(self.theme.accent)
            .style(self.theme.surface)
            .title(" Space → Shortcuts ")
            .title_bottom(" Esc cancel · / edit Query ");
        let inner = block.inner(popup);
        frame.render_widget(block, popup);
        let cells =
            Layout::horizontal(vec![Constraint::Ratio(1, columns as u32); columns]).split(inner);
        let settings = &session.state().settings;
        for (column, cell) in cells.iter().enumerate() {
            frame.render_widget(
                Paragraph::new(if columns == 1 {
                    " Press a key to choose"
                } else if column == 0 {
                    " Search & filters"
                } else {
                    " Scope & session"
                })
                .style(self.theme.accent),
                Rect {
                    height: cell.height.min(1),
                    ..*cell
                },
            );
            let lines: Vec<_> = Shortcut::ALL
                .iter()
                .skip(column * rows)
                .take(rows)
                .map(|(key, shortcut)| {
                    let (style, enabled) = match shortcut {
                        Shortcut::Files => (self.theme.files, settings.mode == SearchMode::Files),
                        Shortcut::Directories => (
                            self.theme.directories,
                            settings.mode == SearchMode::Directories,
                        ),
                        Shortcut::Contents => {
                            (self.theme.contents, settings.mode == SearchMode::Contents)
                        }
                        Shortcut::Regex => (self.theme.contents, settings.regex),
                        Shortcut::Hidden => (self.theme.files, settings.hidden),
                        Shortcut::Ignored => (self.theme.contents, settings.ignored),
                        _ => (self.theme.accent, false),
                    };
                    let key = format!("  {key}  ");
                    let state = match shortcut {
                        Shortcut::Files | Shortcut::Directories | Shortcut::Contents if enabled => {
                            " [active]"
                        }
                        Shortcut::Regex | Shortcut::Hidden | Shortcut::Ignored => {
                            if enabled {
                                " [on]"
                            } else {
                                " [off]"
                            }
                        }
                        _ => "",
                    };
                    Line::from(vec![
                        Span::styled(key, self.theme.badge(style)),
                        Span::styled(format!(" {}{state}", shortcut.label()), style),
                    ])
                })
                .collect();
            frame.render_widget(
                Paragraph::new(lines).style(self.theme.surface),
                Rect {
                    y: cell.y.saturating_add(2),
                    height: cell.height.saturating_sub(2),
                    ..*cell
                },
            );
        }
    }
    #[allow(clippy::too_many_arguments)]
    fn field(
        &self,
        frame: &mut Frame,
        area: Rect,
        label: &str,
        placeholder: &str,
        field: &Field,
        focused: bool,
        invalid: bool,
    ) {
        let prefix = format!(
            "{} {label} ",
            if invalid {
                "!"
            } else if focused {
                ">"
            } else {
                " "
            }
        );
        let available = usize::from(area.width).saturating_sub(prefix.width());
        let row_style = if invalid {
            self.theme.error
        } else if focused {
            self.theme.selected
        } else {
            self.theme.base
        };
        let (text, cursor) = field.visible(available);
        if field.text().is_empty() && !placeholder.is_empty() {
            let clipped = clip_width(placeholder, available);
            let placeholder_style = if self.theme.no_color {
                Style::default().add_modifier(Modifier::DIM)
            } else if invalid {
                self.theme.error.add_modifier(Modifier::DIM)
            } else if focused {
                self.theme.selected.fg(Color::Rgb(127, 132, 156))
            } else {
                self.theme.base.fg(Color::Rgb(108, 112, 134))
            };
            frame.render_widget(
                Paragraph::new(Line::from(vec![
                    Span::raw(prefix.clone()),
                    Span::styled(clipped, placeholder_style),
                ]))
                .style(row_style),
                area,
            );
        } else {
            frame.render_widget(
                Paragraph::new(format!("{prefix}{text}")).style(row_style),
                area,
            );
        }
        if focused
            && self.is_editing()
            && !self.help
            && !self.leader
            && !self.copy_menu
            && available > 0
        {
            frame.set_cursor_position((area.x + prefix.width() as u16 + cursor as u16, area.y));
        }
    }
    fn results(&self, frame: &mut Frame, area: Rect, session: &SearchSession) {
        let state = session.state();
        let window = usize::from(area.height.saturating_sub(2)).max(1);
        let first = state
            .selected_index
            .saturating_sub(window / 2)
            .min(state.results.len().saturating_sub(window));
        let items: Vec<_> = state
            .results
            .iter()
            .enumerate()
            .skip(first)
            .take(window)
            .map(|(index, row)| {
                if state.settings.mode == SearchMode::Contents {
                    let mut lines = Vec::new();
                    if index == first || state.results[index - 1].path != row.path {
                        lines.push(Line::styled(display_text(&row.relative), self.theme.accent));
                    }
                    let mut spans =
                        vec![Span::styled(format!("  {:>5}  ", row.line), self.theme.dim)];
                    spans.extend(self.source_spans(
                        &row.text,
                        &[],
                        &row.matches,
                        usize::from(area.width).saturating_sub(11),
                    ));
                    lines.push(Line::from(spans));
                    ListItem::new(lines)
                } else {
                    ListItem::new(display_text(&row.relative))
                }
            })
            .collect();
        let mut selection = ListState::default()
            .with_selected(state.selected().map(|_| state.selected_index - first));
        let list = List::new(items)
            .block(
                Block::default()
                    .borders(Borders::ALL)
                    .border_type(BorderType::Rounded)
                    .title(format!(
                        " Results · {} {} ",
                        state.results.len(),
                        if state.scanning { "· scanning" } else { "" }
                    ))
                    .border_style(if self.focus == Focus::Results {
                        self.theme.mode(state.settings.mode)
                    } else {
                        self.theme.dim
                    }),
            )
            .style(self.theme.base)
            .highlight_style(self.theme.selected)
            .highlight_symbol("> ");
        frame.render_stateful_widget(list, area, &mut selection);
        if state.results.is_empty() {
            frame.render_widget(
                Paragraph::new(if state.scanning {
                    "Scanning…"
                } else if state.query_error.is_some()
                    || state.include_error.is_some()
                    || state.exclude_error.is_some()
                {
                    "Invalid patterns · edit marked fields"
                } else if state.settings.mode == SearchMode::Contents
                    && state.settings.query.is_empty()
                {
                    "Type a content query to search lines"
                } else if state.settings.mode == SearchMode::Contents {
                    "No matching lines"
                } else {
                    match state.settings.mode {
                        SearchMode::Directories => "No matching directories",
                        _ => "No matching files",
                    }
                })
                .style(self.theme.dim),
                area.inner(ratatui::layout::Margin::new(2, 2)),
            );
        }
    }
    fn preview(&self, frame: &mut Frame, area: Rect, session: &SearchSession) {
        let state = session.state();
        let title = state.selected().map_or_else(
            || " Preview ".into(),
            |row| format!(" {} ", display_text(&row.path.to_string_lossy())),
        );
        let block = Block::default()
            .borders(Borders::ALL)
            .border_type(BorderType::Rounded)
            .title(title)
            .border_style(self.theme.directories);
        let inner = block.inner(area);
        frame.render_widget(block, area);
        let lines = if state.preview.loading {
            vec![Line::raw("Loading preview…")]
        } else if !state.preview.status.is_empty() && state.preview.lines.is_empty() {
            vec![Line::raw(&state.preview.status)]
        } else {
            state
                .preview
                .lines
                .iter()
                .take(usize::from(inner.height.saturating_sub(1)))
                .map(|line| {
                    let mut spans = vec![Span::styled(
                        format!("{:>5}  ", line.number),
                        self.theme.dim,
                    )];
                    spans.extend(self.source_spans(
                        &line.text,
                        &line.spans,
                        &line.matches,
                        usize::from(inner.width).saturating_sub(7),
                    ));
                    Line::from(spans)
                })
                .collect()
        };
        let source_area = Rect {
            height: inner.height.saturating_sub(1),
            ..inner
        };
        frame.render_widget(Paragraph::new(lines).style(self.theme.base), source_area);
        if inner.height > 0 {
            let label = if state.preview.loading || state.preview.lines.is_empty() {
                String::new()
            } else {
                format!(
                    "{} {}–{}/{} · PgUp/Dn{}{}",
                    if state.settings.mode == SearchMode::Directories {
                        "Children"
                    } else {
                        "Lines"
                    },
                    state.preview.top + 1,
                    state.preview.top
                        + state
                            .preview
                            .lines
                            .len()
                            .min(usize::from(source_area.height)),
                    state.preview.total_lines,
                    if state.preview.status.is_empty() {
                        ""
                    } else {
                        " · "
                    },
                    state.preview.status
                )
            };
            frame.render_widget(
                Paragraph::new(label).style(self.theme.dim),
                Rect::new(inner.x, inner.bottom() - 1, inner.width, 1),
            );
        }
    }
    fn source_spans(
        &self,
        text: &str,
        syntax: &[PreviewSpan],
        matches: &[std::ops::Range<usize>],
        width: usize,
    ) -> Vec<Span<'static>> {
        // Both range lists are ordered raw UTF-8 offsets. Walk only the visible
        // prefix, advancing each range cursor once instead of testing every
        // match for every grapheme. Keep each displayed cluster together even
        // when a syntax or match boundary falls inside it. The source offsets
        // remain raw UTF-8 bytes; escaping happens only after segmentation.
        // Bound runs of zero-width clusters too.
        let (mut syntax_index, mut match_index, mut cells) = (0, 0, 0);
        let mut spans: Vec<Span<'static>> = Vec::new();
        for (offset, grapheme) in text
            .grapheme_indices(true)
            .take(width.saturating_mul(4).saturating_add(32))
        {
            if cells >= width {
                break;
            }
            let displayed = display_text(grapheme);
            let grapheme_width = displayed.width();
            if cells + grapheme_width > width {
                break;
            }
            cells += grapheme_width;
            while syntax_index < syntax.len() && syntax[syntax_index].range.end <= offset {
                syntax_index += 1;
            }
            while match_index < matches.len() && matches[match_index].end <= offset {
                match_index += 1;
            }
            let mut style = self.theme.base;
            if !self.theme.no_color
                && let Some(syntax) = syntax
                    .get(syntax_index)
                    .filter(|span| span.range.contains(&offset))
            {
                style = style.fg(Color::Rgb(
                    syntax.foreground[0],
                    syntax.foreground[1],
                    syntax.foreground[2],
                ));
                if syntax.bold {
                    style = style.add_modifier(Modifier::BOLD);
                }
                if syntax.italic {
                    style = style.add_modifier(Modifier::ITALIC);
                }
                if syntax.underline {
                    style = style.add_modifier(Modifier::UNDERLINED);
                }
            }
            if matches
                .get(match_index)
                .is_some_and(|range| range.start < offset + grapheme.len() && range.end > offset)
            {
                style = if self.theme.no_color {
                    style.add_modifier(Modifier::BOLD | Modifier::UNDERLINED)
                } else {
                    style
                        .bg(Color::Rgb(249, 226, 175))
                        .fg(Color::Rgb(30, 30, 46))
                };
            }
            if let Some(last) = spans.last_mut().filter(|span| span.style == style) {
                last.content.to_mut().push_str(&displayed);
            } else {
                spans.push(Span::styled(displayed, style));
            }
        }
        spans
    }
}

fn clip_width(text: &str, max_width: usize) -> String {
    let mut clipped = String::new();
    let mut used = 0;
    for grapheme in text.graphemes(true) {
        let cells = grapheme.width();
        if used + cells > max_width {
            break;
        }
        used += cells;
        clipped.push_str(grapheme);
    }
    clipped
}

fn tail_text(text: &str, max_width: usize) -> String {
    if text.width() <= max_width {
        return text.to_owned();
    }
    if max_width == 0 {
        return String::new();
    }
    if max_width == 1 {
        return "…".into();
    }
    let budget = max_width - 1;
    let mut kept = Vec::new();
    let mut used = 0;
    for grapheme in text.graphemes(true).rev() {
        let cells = grapheme.width();
        if used + cells > budget {
            break;
        }
        used += cells;
        kept.push(grapheme);
    }
    let mut out = String::from("…");
    for grapheme in kept.into_iter().rev() {
        out.push_str(grapheme);
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::{Duration, Instant};

    fn settled(session: &mut SearchSession) {
        let deadline = Instant::now() + Duration::from_secs(5);
        while session.state().scanning
            || session.state().preview.loading
            || session.state().scope_loading
        {
            assert!(Instant::now() < deadline, "session did not settle");
            session.wait(Duration::from_millis(20));
        }
    }

    #[test]
    fn ctrl_p_and_n_select_results_in_every_mode_and_field_without_editing() {
        let root = tempfile::tempdir().unwrap();
        for name in ["a-needle", "b-needle", "c-needle"] {
            let directory = root.path().join(name);
            std::fs::create_dir(&directory).unwrap();
            std::fs::write(directory.join("needle.txt"), "needle\n").unwrap();
        }
        let mut session = SearchSession::open(root.path()).unwrap();
        session.command(Command::SetQuery("needle".into()));
        session.command(Command::SetInclude("needle".into()));
        session.command(Command::SetExclude("blocked".into()));
        for mode in [
            SearchMode::Files,
            SearchMode::Directories,
            SearchMode::Contents,
        ] {
            session.command(Command::SetMode(mode));
            settled(&mut session);
            assert_eq!(session.state().results.len(), 3);
            let mut ui = Workbench::new(&session);
            for field in [
                &mut ui.query,
                &mut ui.include,
                &mut ui.exclude,
                &mut ui.scope,
            ] {
                field.input.handle(InputRequest::GoToStart);
                field.input.handle(InputRequest::GoToNextChar);
            }
            for focus in [
                Focus::Results,
                Focus::Query,
                Focus::Include,
                Focus::Exclude,
                Focus::Scope,
            ] {
                ui.focus = focus;
                session.command(Command::Select(0));
                let settings = session.state().settings.clone();
                let generation = session.state().generation;
                let fields = |ui: &Workbench| {
                    [&ui.query, &ui.include, &ui.exclude, &ui.scope]
                        .map(|field| (field.text().to_owned(), field.cursor_byte()))
                };
                let before = fields(&ui);
                for (key, expected) in [('p', 0), ('n', 1), ('n', 2), ('n', 2), ('p', 1)] {
                    assert!(!ui.key(
                        &mut session,
                        KeyEvent::new(KeyCode::Char(key), KeyModifiers::CONTROL),
                    ));
                    ui.observe(&session);
                    assert_eq!(session.state().selected_index, expected);
                    assert_eq!(session.state().settings, settings);
                    assert_eq!(session.state().generation, generation);
                    assert_eq!(fields(&ui), before);
                    assert_eq!(ui.focus, focus);
                }
            }
        }
    }

    #[test]
    fn modified_normal_arrows_do_not_browse_and_insert_arrows_edit() {
        let root = tempfile::tempdir().unwrap();
        std::fs::create_dir(root.path().join("child")).unwrap();
        std::fs::write(root.path().join("child/file"), "content").unwrap();
        let mut session = SearchSession::open(root.path()).unwrap();
        settled(&mut session);
        let mut ui = Workbench::new(&session);
        ui.focus = Focus::Results;
        for modifiers in [
            KeyModifiers::CONTROL,
            KeyModifiers::SHIFT,
            KeyModifiers::ALT,
        ] {
            for code in [KeyCode::Left, KeyCode::Right, KeyCode::Up, KeyCode::Down] {
                ui.key(&mut session, KeyEvent::new(code, modifiers));
                assert!(!session.state().scope_loading);
                assert_eq!(session.state().settings.scope, root.path());
            }
        }
        ui.focus = Focus::Query;
        ui.query.set("abc".into());
        ui.key(
            &mut session,
            KeyEvent::new(KeyCode::Left, KeyModifiers::NONE),
        );
        ui.key(
            &mut session,
            KeyEvent::new(KeyCode::Char('X'), KeyModifiers::NONE),
        );
        assert_eq!(ui.query.text(), "abXc");
        assert_eq!(session.state().settings.scope, root.path());
    }

    #[test]
    fn alt_combinations_leave_fields_scope_and_overlays_unchanged() {
        let root = tempfile::tempdir().unwrap();
        std::fs::create_dir(root.path().join("child")).unwrap();
        let mut session = SearchSession::open(root.path()).unwrap();
        session.command(Command::SetQuery("one two".into()));
        session.command(Command::ApplyScope("child".into()));
        settled(&mut session);
        let mut ui = Workbench::new(&session);
        for focus in [Focus::Results, Focus::Query] {
            ui.focus = focus;
            ui.query.set("one two".into());
            let settings = session.state().settings.clone();
            let generation = session.state().generation;
            for code in [
                KeyCode::Char('b'),
                KeyCode::Char('f'),
                KeyCode::Char('d'),
                KeyCode::Char('H'),
                KeyCode::Char('c'),
                KeyCode::Backspace,
                KeyCode::Delete,
                KeyCode::Left,
                KeyCode::Up,
            ] {
                assert!(!ui.key(&mut session, KeyEvent::new(code, KeyModifiers::ALT)));
                assert_eq!(ui.query.text(), "one two");
                assert_eq!(ui.query.cursor_byte(), 7);
                assert_eq!(session.state().settings, settings);
                assert_eq!(session.state().generation, generation);
                assert_eq!(ui.focus, focus);
            }
        }
        ui.leader = true;
        ui.key(
            &mut session,
            KeyEvent::new(KeyCode::Char('u'), KeyModifiers::ALT),
        );
        assert!(ui.leader && !session.state().scope_loading);
        ui.leader = false;
        ui.help = true;
        ui.key(&mut session, KeyEvent::new(KeyCode::Esc, KeyModifiers::ALT));
        assert!(ui.help);
    }

    fn field_with_cursor(marked: &str) -> Field {
        let (before, after) = marked.split_once('|').unwrap();
        Field {
            input: Input::new(format!("{before}{after}")).with_cursor(before.chars().count()),
        }
    }

    #[test]
    fn ctrl_w_deletes_whitespace_then_the_previous_word_at_the_cursor() {
        for (before, after) in [
            ("|", "|"),
            ("|word", "|word"),
            ("   |tail", "|tail"),
            ("one| two", "| two"),
            ("one two|", "one |"),
            ("one two   |", "one |"),
            ("one \t two|", "one \t |"),
            ("one path/to-file.rs|", "one |"),
            ("한글 café 😀 |tail", "한글 café |tail"),
            ("one tw|o three", "one |o three"),
            ("one\u{2003}two|", "one\u{2003}|"),
            ("cafe\u{301}|", "|"),
        ] {
            let mut field = field_with_cursor(before);
            field.edit(KeyEvent::new(KeyCode::Char('w'), KeyModifiers::CONTROL));
            let expected = field_with_cursor(after);
            assert_eq!(field.text(), expected.text(), "input: {before:?}");
            assert_eq!(
                field.cursor_byte(),
                expected.cursor_byte(),
                "input: {before:?}"
            );
        }
    }

    #[test]
    fn ctrl_y_copy_menu_chooses_path_location_or_directory_without_disturbing_mode() {
        use crate::action::Action;
        let root = tempfile::tempdir().unwrap();
        let sub = root.path().join("sub");
        std::fs::create_dir(&sub).unwrap();
        let file = sub.join("alpha.rs");
        std::fs::write(&file, "first\nneedle line\n").unwrap();
        let mut session = SearchSession::open(root.path()).unwrap();
        settled(&mut session);
        let mut ui = Workbench::new(&session);

        // Ctrl-Y opens copy menu in both Results and edit fields; Alt is ignored; Esc preserves focus.
        for focus in [Focus::Query, Focus::Results] {
            ui.focus = focus;
            assert!(!ui.key(
                &mut session,
                KeyEvent::new(KeyCode::Char('y'), KeyModifiers::CONTROL),
            ));
            assert!(ui.copy_menu);
            assert_eq!(ui.focus, focus);
            assert!(!ui.key(
                &mut session,
                KeyEvent::new(KeyCode::Char('p'), KeyModifiers::ALT),
            ));
            assert!(ui.copy_menu);
            assert!(!ui.key(
                &mut session,
                KeyEvent::new(KeyCode::Esc, KeyModifiers::NONE)
            ));
            assert!(!ui.copy_menu);
            assert_eq!(ui.focus, focus);
        }

        // p, Enter, and second Ctrl-Y copy the file path.
        for key in [
            KeyEvent::new(KeyCode::Char('p'), KeyModifiers::NONE),
            KeyEvent::new(KeyCode::Enter, KeyModifiers::NONE),
            KeyEvent::new(KeyCode::Char('y'), KeyModifiers::CONTROL),
        ] {
            assert!(!ui.key(
                &mut session,
                KeyEvent::new(KeyCode::Char('y'), KeyModifiers::CONTROL),
            ));
            assert!(ui.copy_menu);
            assert!(!ui.key(&mut session, key));
            assert!(!ui.copy_menu);
            assert_eq!(
                session.take_action(),
                Some(Action::CopyPath { path: file.clone() })
            );
        }

        // In Files mode, 'l' leaves the menu open and emits no action; 'd' copies parent dir.
        assert!(!ui.key(
            &mut session,
            KeyEvent::new(KeyCode::Char('y'), KeyModifiers::CONTROL),
        ));
        assert!(!ui.key(
            &mut session,
            KeyEvent::new(KeyCode::Char('l'), KeyModifiers::NONE),
        ));
        assert!(ui.copy_menu);
        assert!(session.take_action().is_none());
        assert!(!ui.key(
            &mut session,
            KeyEvent::new(KeyCode::Char('d'), KeyModifiers::NONE),
        ));
        assert!(!ui.copy_menu);
        assert_eq!(
            session.take_action(),
            Some(Action::CopyPath { path: sub.clone() })
        );

        // In Contents mode, 'l' copies path:line.
        session.command(Command::SetMode(SearchMode::Contents));
        session.command(Command::SetQuery("needle".into()));
        settled(&mut session);
        ui.observe(&session);
        assert!(!ui.key(
            &mut session,
            KeyEvent::new(KeyCode::Char('y'), KeyModifiers::CONTROL),
        ));
        assert!(ui.copy_menu);
        assert!(!ui.key(
            &mut session,
            KeyEvent::new(KeyCode::Char('l'), KeyModifiers::NONE),
        ));
        assert!(!ui.copy_menu);
        assert_eq!(
            session.take_action(),
            Some(Action::CopyLocation {
                path: file.clone(),
                line: 2,
            })
        );

        // Ctrl-C exits even while copy_menu is open.
        assert!(!ui.key(
            &mut session,
            KeyEvent::new(KeyCode::Char('y'), KeyModifiers::CONTROL),
        ));
        assert!(ui.copy_menu);
        assert!(ui.key(
            &mut session,
            KeyEvent::new(KeyCode::Char('c'), KeyModifiers::CONTROL),
        ));
        ui.copy_menu = false;

        // With no results, Ctrl-Y does not open the menu and sets the message.
        session.command(Command::SetQuery("no-such-match".into()));
        settled(&mut session);
        ui.observe(&session);
        assert!(!ui.key(
            &mut session,
            KeyEvent::new(KeyCode::Char('y'), KeyModifiers::CONTROL),
        ));
        assert!(!ui.copy_menu);
        assert!(session.state().message.contains("Nothing selected"));
    }

    #[test]
    fn tail_text_and_clip_width_preserve_grapheme_boundaries() {
        assert_eq!(tail_text("abc", 5), "abc");
        assert_eq!(tail_text("abcdef", 4), "…def");
        assert_eq!(tail_text("a/한글/file.rs", 10), "…/file.rs");
        assert_eq!(tail_text("a/👨‍👩‍👧‍👦/b", 5), "…👨‍👩‍👧‍👦/b");
        assert_eq!(tail_text("a/👨‍👩‍👧‍👦/b", 4), "…/b");
        assert_eq!(clip_width("fuzzy file path", 10), "fuzzy file");
        assert_eq!(clip_width("한글테스트", 5), "한글");
    }

    #[test]
    fn navigate_first_mode_switching_and_vertical_field_traversal() {
        let root = tempfile::tempdir().unwrap();
        let sub = root.path().join("sub");
        std::fs::create_dir(&sub).unwrap();
        std::fs::write(sub.join("item.rs"), "needle\n").unwrap();
        let mut session = SearchSession::open(root.path()).unwrap();
        settled(&mut session);
        let mut ui = Workbench::new(&session);
        assert_eq!(ui.focus, Focus::Results);

        // 1-key 'c' enters Contents and focuses Query immediately.
        ui.key(
            &mut session,
            KeyEvent::new(KeyCode::Char('c'), KeyModifiers::NONE),
        );
        assert_eq!(session.state().settings.mode, SearchMode::Contents);
        assert_eq!(ui.focus, Focus::Query);

        // Down steps Query -> Include -> Exclude -> Results; Up reverses within fields.
        ui.key(
            &mut session,
            KeyEvent::new(KeyCode::Down, KeyModifiers::NONE),
        );
        assert_eq!(ui.focus, Focus::Include);
        ui.key(
            &mut session,
            KeyEvent::new(KeyCode::Down, KeyModifiers::NONE),
        );
        assert_eq!(ui.focus, Focus::Exclude);
        ui.key(&mut session, KeyEvent::new(KeyCode::Up, KeyModifiers::NONE));
        assert_eq!(ui.focus, Focus::Include);
        ui.key(&mut session, KeyEvent::new(KeyCode::Up, KeyModifiers::NONE));
        assert_eq!(ui.focus, Focus::Query);

        // Tab / Shift-Tab / F1-F3 switch search modes without leaving edit focus.
        ui.key(
            &mut session,
            KeyEvent::new(KeyCode::Tab, KeyModifiers::NONE),
        );
        assert_eq!(session.state().settings.mode, SearchMode::Files);
        assert_eq!(ui.focus, Focus::Query);
        ui.key(
            &mut session,
            KeyEvent::new(KeyCode::BackTab, KeyModifiers::SHIFT),
        );
        assert_eq!(session.state().settings.mode, SearchMode::Contents);
        assert_eq!(ui.focus, Focus::Query);
        ui.key(
            &mut session,
            KeyEvent::new(KeyCode::F(2), KeyModifiers::NONE),
        );
        assert_eq!(session.state().settings.mode, SearchMode::Directories);
        assert_eq!(ui.focus, Focus::Query);
        ui.key(
            &mut session,
            KeyEvent::new(KeyCode::F(1), KeyModifiers::NONE),
        );
        assert_eq!(session.state().settings.mode, SearchMode::Files);
        assert_eq!(ui.focus, Focus::Query);
        ui.key(
            &mut session,
            KeyEvent::new(KeyCode::F(3), KeyModifiers::NONE),
        );
        assert_eq!(session.state().settings.mode, SearchMode::Contents);
        assert_eq!(ui.focus, Focus::Query);

        // Ctrl-R toggles Regex while editing.
        assert!(!session.state().settings.regex);
        ui.key(
            &mut session,
            KeyEvent::new(KeyCode::Char('r'), KeyModifiers::CONTROL),
        );
        assert!(session.state().settings.regex);

        // Stepping down from Exclude reaches Results; 'd' stays in Results for yazi navigation.
        ui.key(
            &mut session,
            KeyEvent::new(KeyCode::Down, KeyModifiers::NONE),
        );
        ui.key(
            &mut session,
            KeyEvent::new(KeyCode::Down, KeyModifiers::NONE),
        );
        ui.key(
            &mut session,
            KeyEvent::new(KeyCode::Down, KeyModifiers::NONE),
        );
        assert_eq!(ui.focus, Focus::Results);
        ui.key(
            &mut session,
            KeyEvent::new(KeyCode::Char('d'), KeyModifiers::NONE),
        );
        assert_eq!(session.state().settings.mode, SearchMode::Directories);
        assert_eq!(ui.focus, Focus::Results);
        settled(&mut session);

        // Right/'l' enters directory, Left/'h' exits & selects it, Backspace goes Back, ']' Forward.
        ui.key(
            &mut session,
            KeyEvent::new(KeyCode::Char('l'), KeyModifiers::NONE),
        );
        settled(&mut session);
        assert_eq!(session.state().settings.scope, sub);
        ui.key(
            &mut session,
            KeyEvent::new(KeyCode::Char('h'), KeyModifiers::NONE),
        );
        settled(&mut session);
        assert_eq!(session.state().settings.scope, root.path());
        assert_eq!(session.state().selected().unwrap().path, sub);
        ui.key(
            &mut session,
            KeyEvent::new(KeyCode::Backspace, KeyModifiers::NONE),
        );
        settled(&mut session);
        assert_eq!(session.state().settings.scope, sub);
        ui.key(
            &mut session,
            KeyEvent::new(KeyCode::Char(']'), KeyModifiers::NONE),
        );
        settled(&mut session);
        assert_eq!(session.state().settings.scope, root.path());
    }
}
