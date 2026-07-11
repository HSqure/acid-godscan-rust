use std::{collections::BTreeMap, io, sync::{Arc, mpsc::{self, Receiver, Sender}}, thread, time::{Duration, Instant}};

use anyhow::Result;
use crossterm::event::{self, Event, KeyCode, KeyEvent, KeyEventKind, KeyModifiers};
use godscan_core::{CancellationToken, FileMetrics, RiskLevel, ScanEvent, ScanOptions, ScanReport, scan_project};
use ratatui::{
    DefaultTerminal, Frame,
    buffer::Buffer,
    layout::{Constraint, Layout, Rect},
    style::{Color, Modifier, Style},
    symbols,
    text::{Line, Span, Text},
    widgets::{Axis, BarChart, Block, Borders, Cell, Chart, Dataset, GraphType, Gauge, Paragraph, Row, Table, TableState, Tabs, Widget, Wrap},
};

const ACID: Color = Color::Rgb(190, 255, 0);
const CYAN: Color = Color::Rgb(0, 244, 255);
const VIOLET: Color = Color::Rgb(215, 0, 255);
const MAGENTA: Color = Color::Rgb(255, 35, 170);
const ORANGE: Color = Color::Rgb(255, 141, 36);
const DIM: Color = Color::Rgb(104, 115, 116);
const PANEL: Color = Color::Rgb(15, 19, 22);

pub fn run(options: ScanOptions) -> Result<()> {
    ratatui::run(|terminal| App::new(options).run(terminal)).map_err(Into::into)
}

struct App {
    options: ScanOptions,
    tx: Sender<ScanEvent>,
    rx: Receiver<ScanEvent>,
    provisional: BTreeMap<String, FileMetrics>,
    report: Option<ScanReport>,
    phase: String,
    phase_detail: String,
    done: u32,
    total: u32,
    warnings: Vec<String>,
    selected: usize,
    table_state: TableState,
    tab: usize,
    tick: u64,
    reveal: f64,
    scanning: bool,
    quit: bool,
    filter: String,
    input_mode: bool,
    last_frame: Instant,
    cancellation: CancellationToken,
}

impl App {
    fn new(options: ScanOptions) -> Self {
        let (tx, rx) = mpsc::channel();
        let mut table_state = TableState::default();
        table_state.select(Some(0));
        let cancellation = CancellationToken::default();
        let mut app = Self {
            options, tx, rx, provisional: BTreeMap::new(), report: None,
            phase: "boot".into(), phase_detail: "initializing Rust scan engine".into(),
            done: 0, total: 0, warnings: Vec::new(), selected: 0,
            table_state, tab: 0,
            tick: 0, reveal: 0.0, scanning: false, quit: false, filter: String::new(),
            input_mode: false, last_frame: Instant::now(), cancellation,
        };
        app.start_scan();
        app
    }

    fn start_scan(&mut self) {
        if self.scanning { return; }
        self.provisional.clear(); self.report = None; self.done = 0; self.total = 0;
        self.warnings.clear(); self.reveal = 0.0; self.scanning = true;
        let tx = self.tx.clone();
        self.cancellation = CancellationToken::default();
        self.options.cancellation = self.cancellation.clone();
        let options = self.options.clone();
        let cancellation = self.cancellation.clone();
        thread::spawn(move || {
            let event_tx = tx.clone();
            let sink = Arc::new(move |event: ScanEvent| { let _ = event_tx.send(event); });
            if let Err(error) = scan_project(options, sink) {
                let code = if cancellation.is_cancelled() { "SCAN_CANCELLED" } else { "SCAN_FAILED" };
                let _ = tx.send(ScanEvent::Failed { code: code.into(), message: format!("{error:#}") });
            }
        });
    }

    fn run(mut self, terminal: &mut DefaultTerminal) -> io::Result<()> {
        while !self.quit {
            self.drain_events();
            let elapsed = self.last_frame.elapsed();
            if elapsed >= Duration::from_millis(50) { self.tick += 1; self.reveal = (self.reveal + 0.055).min(1.0); self.last_frame = Instant::now(); }
            terminal.draw(|frame| self.draw(frame))?;
            self.handle_input()?;
        }
        Ok(())
    }

    fn drain_events(&mut self) {
        while let Ok(event) = self.rx.try_recv() {
            match event {
                ScanEvent::Started { .. } => { self.phase = "discover".into(); }
                ScanEvent::Phase { name, detail } => { self.phase = name; self.phase_detail = detail.unwrap_or_default(); }
                ScanEvent::Discovered { files } => { self.total = files; }
                ScanEvent::Progress { done, total, .. } => { self.done = done; self.total = total; }
                ScanEvent::FileAnalyzed { file, .. } => { self.provisional.insert(file.path.clone(), file); }
                ScanEvent::Warning { code, message, path } => { self.warnings.push(format!("{code}: {}{message}", path.map(|p| format!("{p}: ")).unwrap_or_default())); }
                ScanEvent::Completed { report } => { self.done = report.summary.files; self.total = report.summary.files; self.phase = "complete".into(); self.phase_detail = format!("{} ms / {} cache hits", report.summary.elapsed_ms, report.summary.cache_hits); self.report = Some(report); self.scanning = false; self.reveal = 0.0; }
                ScanEvent::Failed { code, message } => { self.phase = if code == "SCAN_CANCELLED" { "cancelled".into() } else { "failed".into() }; self.phase_detail = format!("{code}: {message}"); self.scanning = false; }
            }
        }
        let len = self.filtered_files().len();
        if len == 0 { self.selected = 0; self.table_state.select(None); }
        else { self.selected = self.selected.min(len - 1); self.table_state.select(Some(self.selected)); }
    }

    fn handle_input(&mut self) -> io::Result<()> {
        if !event::poll(Duration::from_millis(35))? { return Ok(()); }
        let Event::Key(key) = event::read()? else { return Ok(()); };
        if key.kind != KeyEventKind::Press { return Ok(()); }
        if self.input_mode { return self.handle_filter_input(key); }
        match key.code {
            KeyCode::Char('q') | KeyCode::Esc => { self.cancellation.cancel(); self.quit = true; },
            KeyCode::Char('c') if key.modifiers.contains(KeyModifiers::CONTROL) => { self.cancellation.cancel(); self.quit = true; },
            KeyCode::Char('1') => self.tab = 0,
            KeyCode::Char('2') => self.tab = 1,
            KeyCode::Char('3') => self.tab = 2,
            KeyCode::Char('4') => self.tab = 3,
            KeyCode::Tab => self.tab = (self.tab + 1) % 4,
            KeyCode::BackTab => self.tab = (self.tab + 3) % 4,
            KeyCode::Down | KeyCode::Char('j') => self.move_selection(1),
            KeyCode::Up | KeyCode::Char('k') => self.move_selection(-1),
            KeyCode::Char('/') => self.input_mode = true,
            KeyCode::Char('r') => self.start_scan(),
            KeyCode::Char('x') if self.scanning => { self.cancellation.cancel(); self.phase_detail = "cancelling active scan".into(); },
            _ => {}
        }
        Ok(())
    }

    fn handle_filter_input(&mut self, key: KeyEvent) -> io::Result<()> {
        match key.code {
            KeyCode::Esc | KeyCode::Enter => self.input_mode = false,
            KeyCode::Backspace => { self.filter.pop(); self.selected = 0; },
            KeyCode::Char(ch) if !key.modifiers.contains(KeyModifiers::CONTROL) => { self.filter.push(ch); self.selected = 0; }
            _ => {}
        }
        Ok(())
    }

    fn move_selection(&mut self, delta: isize) {
        let len = self.filtered_files().len();
        if len == 0 { return; }
        self.selected = (self.selected as isize + delta).clamp(0, len as isize - 1) as usize;
        self.table_state.select(Some(self.selected));
    }

    fn all_files(&self) -> Vec<&FileMetrics> {
        if let Some(report) = &self.report { report.files.iter().collect() }
        else {
            let mut files: Vec<_> = self.provisional.values().collect();
            files.sort_by(|a, b| b.loc.cmp(&a.loc)); files
        }
    }

    fn filtered_files(&self) -> Vec<&FileMetrics> {
        let query = self.filter.to_lowercase();
        self.all_files().into_iter().filter(|file| query.is_empty() || file.path.to_lowercase().contains(&query) || file.module.to_lowercase().contains(&query)).collect()
    }

    fn draw(&mut self, frame: &mut Frame) {
        let area = frame.area();
        frame.render_widget(Block::default().style(Style::default().bg(Color::Rgb(3, 6, 8))), area);
        let [header, body, footer] = Layout::vertical([Constraint::Length(4), Constraint::Min(12), Constraint::Length(2)]).areas(area);
        self.draw_header(frame, header);
        match self.tab { 0 => self.draw_overview(frame, body), 1 => self.draw_files(frame, body), 2 => self.draw_coupling(frame, body), _ => self.draw_agent(frame, body) }
        self.draw_footer(frame, footer);
    }

    fn draw_header(&self, frame: &mut Frame, area: Rect) {
        let pulse = if (self.tick / 6) % 2 == 0 { ACID } else { CYAN };
        let [brand, status] = Layout::horizontal([Constraint::Percentage(62), Constraint::Percentage(38)]).areas(area);
        let title = Line::from(vec![Span::styled(" ACID//", Style::default().fg(VIOLET).add_modifier(Modifier::BOLD)), Span::styled("GODSCAN ", Style::default().fg(ACID).add_modifier(Modifier::BOLD)), Span::styled("RUST CORE v0.2", Style::default().fg(DIM))]);
        let tabs = Tabs::new(["01 OVERVIEW", "02 FILES", "03 COUPLING", "04 AGENT"])
            .select(self.tab).highlight_style(Style::default().fg(Color::Black).bg(pulse).add_modifier(Modifier::BOLD))
            .style(Style::default().fg(DIM)).divider("  ").block(panel(title));
        frame.render_widget(tabs, brand);
        let ratio = if self.total == 0 { 0.0 } else { self.done as f64 / self.total as f64 };
        let label = format!("{}  {}/{}  {}", self.phase.to_uppercase(), self.done, self.total, self.phase_detail);
        let gauge = Gauge::default().block(panel(Line::from(Span::styled(" SCAN STREAM ", Style::default().fg(CYAN)))))
            .gauge_style(Style::default().fg(pulse).bg(PANEL).add_modifier(Modifier::BOLD)).ratio(ratio.clamp(0.0, 1.0)).label(label);
        frame.render_widget(gauge, status);
    }

    fn draw_overview(&mut self, frame: &mut Frame, area: Rect) {
        let [kpis, lower] = Layout::vertical([Constraint::Length(5), Constraint::Min(8)]).areas(area);
        self.draw_kpis(frame, kpis);
        let [left, right] = Layout::horizontal([Constraint::Percentage(61), Constraint::Percentage(39)]).areas(lower);
        self.draw_priority_table(frame, left, 12);
        let [bar, line, pie] = Layout::vertical([Constraint::Percentage(32), Constraint::Percentage(34), Constraint::Percentage(34)]).areas(right);
        self.draw_risk_bars(frame, bar);
        self.draw_loc_line(frame, line);
        self.draw_pie(frame, pie);
    }

    fn draw_kpis(&self, frame: &mut Frame, area: Rect) {
        let [a, b, c, d, e] = Layout::horizontal([Constraint::Percentage(20); 5]).areas(area);
        let (files, loc, gods, cycles, cross) = if let Some(report) = &self.report {
            (report.summary.files, report.summary.total_loc, report.summary.god_components, report.summary.cycles, report.summary.cross_module_ratio * 100.0)
        } else { (self.provisional.len() as u32, self.provisional.values().map(|f| f.loc as u64).sum(), self.provisional.values().filter(|f| f.loc >= self.options.threshold).count() as u32, 0, 0.0) };
        for (area, label, value, color) in [(a, "FILES", files.to_string(), CYAN), (b, "LINES", compact(loc), ACID), (c, "GOD > LIMIT", gods.to_string(), MAGENTA), (d, "CYCLES", cycles.to_string(), VIOLET), (e, "CROSS-MODULE", format!("{cross:.1}%"), ORANGE)] {
            let text = Text::from(vec![Line::from(Span::styled(value, Style::default().fg(color).add_modifier(Modifier::BOLD))), Line::from(Span::styled(label, Style::default().fg(DIM)))]).centered();
            frame.render_widget(Paragraph::new(text).block(panel(Line::default())), area);
        }
    }

    fn draw_priority_table(&mut self, frame: &mut Frame, area: Rect, limit: usize) {
        let rows = self
            .filtered_files()
            .into_iter()
            .take(limit)
            .map(|file| {
                Row::new(vec![
                    Cell::from(file.risk.to_string()).style(risk_style(file.risk)),
                    Cell::from(format!("{:05.1}", file.god_score)),
                    Cell::from(file.loc.to_string()),
                    Cell::from(format!("{}/{}", file.fan_in, file.fan_out)),
                    Cell::from(file.path.clone()),
                ])
            })
            .collect::<Vec<_>>();
        let header = Row::new(["RISK", "SCORE", "LOC", "IN/OUT", "PATH"])
            .style(Style::default().fg(CYAN).add_modifier(Modifier::BOLD));
        let title = Line::from(vec![
            Span::styled(" PRIORITY QUEUE ", Style::default().fg(ACID)),
            Span::styled(filter_label(&self.filter), Style::default().fg(DIM)),
        ]);
        let table = Table::new(
            rows,
            [
                Constraint::Length(10),
                Constraint::Length(7),
                Constraint::Length(7),
                Constraint::Length(8),
                Constraint::Min(20),
            ],
        )
        .header(header)
        .row_highlight_style(
            Style::default()
                .fg(Color::Black)
                .bg(ACID)
                .add_modifier(Modifier::BOLD),
        )
        .highlight_symbol("▌ ")
        .block(panel(title));
        frame.render_stateful_widget(table, area, &mut self.table_state);
    }

    fn draw_files(&mut self, frame: &mut Frame, area: Rect) {
        let [table_area, detail] = Layout::horizontal([Constraint::Percentage(68), Constraint::Percentage(32)]).areas(area);
        self.draw_priority_table(frame, table_area, usize::MAX);
        let files = self.filtered_files();
        let content = files.get(self.selected).map(|file| {
            let mut lines = vec![Line::from(Span::styled(&file.path, Style::default().fg(ACID).add_modifier(Modifier::BOLD))), Line::from(""), metric_line("score", format!("{:.1} / hotspot {:.1}", file.god_score, file.hotspot_score)), metric_line("size", format!("{} LOC / max fn {}", file.loc, file.max_function_lines)), metric_line("structure", format!("cognitive {} / JSX depth {}", file.cognitive_proxy, file.max_jsx_depth)), metric_line("react", format!("hooks {} / effects {}", file.hooks, file.effect_hooks)), metric_line("coupling", format!("in {} / out {} / cycle {}", file.fan_in, file.fan_out, file.cycle_size)), metric_line("responsibility", format!("classes {} / surface {}", file.responsibility_count, file.effect_surface)), Line::from(""), Line::from(Span::styled("WHY", Style::default().fg(VIOLET).add_modifier(Modifier::BOLD)))];
            lines.extend(file.reasons.iter().map(|reason| Line::from(format!("• {reason}")))); lines
        }).unwrap_or_else(|| vec![Line::from("No matching file")]);
        frame.render_widget(Paragraph::new(content).wrap(Wrap { trim: false }).block(panel(Line::from(Span::styled(" SIGNAL BREAKDOWN ", Style::default().fg(VIOLET))))), detail);
    }

    fn draw_coupling(&self, frame: &mut Frame, area: Rect) {
        let [cycles, hubs] = Layout::horizontal([Constraint::Percentage(50), Constraint::Percentage(50)]).areas(area);
        let cycle_lines = if let Some(report) = &self.report {
            report.cycles.iter().enumerate().flat_map(|(index, cycle)| {
                let mut lines = vec![Line::from(Span::styled(format!("CYCLE {:02} · {} nodes", index + 1, cycle.len()), Style::default().fg(MAGENTA).add_modifier(Modifier::BOLD)))];
                lines.extend(cycle.iter().map(|path| Line::from(format!("  ↳ {path}")))); lines.push(Line::from("")); lines
            }).collect::<Vec<_>>()
        } else { vec![Line::from("Dependency graph materializes after parse phase.")] };
        frame.render_widget(Paragraph::new(cycle_lines).wrap(Wrap { trim: false }).block(panel(Line::from(Span::styled(" STRONGLY CONNECTED COMPONENTS ", Style::default().fg(MAGENTA))))), cycles);
        let mut files = self.all_files(); files.sort_by(|a, b| b.fan_in.cmp(&a.fan_in).then_with(|| b.pagerank.total_cmp(&a.pagerank)));
        let rows = files.into_iter().take(30).map(|f| Row::new([f.fan_in.to_string(), f.fan_out.to_string(), format!("{:.4}", f.pagerank), f.cross_module_imports.to_string(), f.path.clone()]));
        let table = Table::new(rows, [Constraint::Length(5), Constraint::Length(5), Constraint::Length(9), Constraint::Length(7), Constraint::Min(20)])
            .header(Row::new(["IN", "OUT", "RANK", "CROSS", "PATH"]).style(Style::default().fg(CYAN).add_modifier(Modifier::BOLD)))
            .block(panel(Line::from(Span::styled(" BLAST-RADIUS HUBS ", Style::default().fg(CYAN)))));
        frame.render_widget(table, hubs);
    }

    fn draw_agent(&self, frame: &mut Frame, area: Rect) {
        let text = Text::from(vec![
            Line::from(Span::styled("AGENT-NATIVE SURFACE", Style::default().fg(ACID).add_modifier(Modifier::BOLD))), Line::from(""),
            cmd("godscan scan --root . --src src --output json --report .godscan/report.json"),
            cmd("godscan scan --root . --src src --output jsonl"),
            cmd("godscan query --report .godscan/report.json --min-risk high --limit 10 --output json"),
            cmd("godscan explain --report .godscan/report.json src/path/File.tsx"),
            cmd("godscan check --root . --src src --fail-on critical"),
            cmd("godscan schema report"), cmd("godscan agent --export .codex/skills/godscan"), Line::from(""),
            Line::from(Span::styled("CONTRACT", Style::default().fg(VIOLET).add_modifier(Modifier::BOLD))),
            Line::from("• stdout is deterministic payload; diagnostics go to stderr"),
            Line::from("• JSONL streams progress before the final report event"),
            Line::from("• query/explain bound context size for coding agents"),
            Line::from("• exit 4 signals a quality-gate failure"),
            Line::from("• schema_version protects downstream Skills from silent breakage"),
        ]);
        frame.render_widget(Paragraph::new(text).wrap(Wrap { trim: false }).block(panel(Line::from(Span::styled(" SKILLS / HEADLESS / CI ", Style::default().fg(ACID))))), area);
    }

    fn draw_risk_bars(&self, frame: &mut Frame, area: Rect) {
        let (critical, high, elevated, low) = if let Some(report) = &self.report { (report.summary.critical, report.summary.high, report.summary.elevated, report.summary.low) } else { (0, 0, 0, self.provisional.len() as u32) };
        let scale = self.reveal;
        let data = [("CRIT", (critical as f64 * scale) as u64), ("HIGH", (high as f64 * scale) as u64), ("ELEV", (elevated as f64 * scale) as u64), ("LOW", (low as f64 * scale) as u64)];
        let chart = BarChart::default().block(panel(Line::from(Span::styled(" RISK BARS ", Style::default().fg(MAGENTA)))))
            .data(&data).bar_width(6).bar_gap(2).bar_style(Style::default().fg(MAGENTA)).value_style(Style::default().fg(ACID).add_modifier(Modifier::BOLD));
        frame.render_widget(chart, area);
    }

    fn draw_loc_line(&self, frame: &mut Frame, area: Rect) {
        let mut files = self.all_files(); files.sort_by(|a, b| b.loc.cmp(&a.loc));
        let points: Vec<(f64, f64)> = files.iter().take(30).enumerate().map(|(index, file)| (index as f64, file.loc as f64 * self.reveal)).collect();
        let x_max = points.len().saturating_sub(1).max(1) as f64;
        let y_max = files.first().map_or(1.0, |file| file.loc as f64).max(1.0);
        let datasets = vec![Dataset::default().name("LOC decay").marker(symbols::Marker::Braille).graph_type(GraphType::Line).style(Style::default().fg(CYAN)).data(&points)];
        let chart = Chart::new(datasets).block(panel(Line::from(Span::styled(" SIZE DECAY LINE ", Style::default().fg(CYAN)))))
            .x_axis(Axis::default().bounds([0.0, x_max]).labels(["1", "30"]).style(Style::default().fg(DIM)))
            .y_axis(Axis::default().bounds([0.0, y_max]).labels([Line::from("0"), Line::from(compact(y_max as u64))]).style(Style::default().fg(DIM)));
        frame.render_widget(chart, area);
    }

    fn draw_pie(&self, frame: &mut Frame, area: Rect) {
        let values = if let Some(report) = &self.report { [report.summary.critical as f64, report.summary.high as f64, report.summary.elevated as f64, report.summary.low as f64] } else { [0.0, 0.0, 0.0, self.provisional.len() as f64] };
        frame.render_widget(PieChart { values, reveal: self.reveal }, area);
    }

    fn draw_footer(&self, frame: &mut Frame, area: Rect) {
        let mode = if self.input_mode { format!("FILTER> {}█", self.filter) } else { "[1-4] tabs  [j/k] select  [/] filter  [x] cancel  [r] rescan  [q] quit".into() };
        let warning = self.warnings.last().map(|w| format!("  ⚠ {w}")).unwrap_or_default();
        frame.render_widget(Paragraph::new(Line::from(vec![Span::styled(mode, Style::default().fg(if self.input_mode { ACID } else { DIM })), Span::styled(warning, Style::default().fg(ORANGE))])).block(Block::default().borders(Borders::TOP).border_style(Style::default().fg(VIOLET))), area);
    }
}

struct PieChart { values: [f64; 4], reveal: f64 }
impl Widget for PieChart {
    fn render(self, area: Rect, buf: &mut Buffer) {
        let block = panel(Line::from(Span::styled(" RISK PIE ", Style::default().fg(VIOLET))));
        let inner = block.inner(area); block.render(area, buf);
        if inner.width < 16 || inner.height < 4 { return; }
        let chart_width = inner.width.saturating_sub(22).max(8);
        let cx = inner.x as f64 + chart_width as f64 / 2.0;
        let cy = inner.y as f64 + inner.height as f64 / 2.0;
        let rx = chart_width as f64 * 0.42;
        let ry = inner.height as f64 * 0.42;
        let total = self.values.iter().sum::<f64>().max(1.0);
        let mut boundaries = [0.0; 4]; let mut cumulative = 0.0;
        for (index, value) in self.values.iter().enumerate() { cumulative += value / total * std::f64::consts::TAU * self.reveal; boundaries[index] = cumulative; }
        let colors = [MAGENTA, ORANGE, VIOLET, ACID];
        for y in inner.top()..inner.bottom() {
            for x in inner.left()..inner.left() + chart_width {
                let dx = (x as f64 + 0.5 - cx) / rx; let dy = (y as f64 + 0.5 - cy) / ry;
                if dx * dx + dy * dy > 1.0 { continue; }
                let angle = (dy.atan2(dx) + std::f64::consts::TAU) % std::f64::consts::TAU;
                let index = boundaries.iter().position(|boundary| angle <= *boundary).unwrap_or(3);
                buf[(x, y)].set_char('●').set_fg(colors[index]);
            }
        }
        let legend_x = inner.x + chart_width + 1;
        for (index, (label, value)) in ["CRITICAL", "HIGH", "ELEVATED", "LOW"].into_iter().zip(self.values).enumerate() {
            let y = inner.y + index as u16;
            if y >= inner.bottom() { break; }
            let text = format!("● {:<8} {:>4.0}", label, value);
            for (offset, ch) in text.chars().enumerate().take(inner.right().saturating_sub(legend_x) as usize) {
                buf[(legend_x + offset as u16, y)].set_char(ch).set_fg(if offset == 0 { colors[index] } else { DIM });
            }
        }
    }
}

fn panel<'a>(title: Line<'a>) -> Block<'a> { Block::default().title(title).borders(Borders::ALL).border_style(Style::default().fg(Color::Rgb(48, 69, 72))).style(Style::default().bg(PANEL)) }
fn risk_style(risk: RiskLevel) -> Style { Style::default().fg(match risk { RiskLevel::Critical => MAGENTA, RiskLevel::High => ORANGE, RiskLevel::Elevated => VIOLET, RiskLevel::Low => ACID }).add_modifier(Modifier::BOLD) }
fn compact(value: u64) -> String { if value >= 1_000_000 { format!("{:.1}M", value as f64 / 1_000_000.0) } else if value >= 1_000 { format!("{:.1}K", value as f64 / 1_000.0) } else { value.to_string() } }
fn filter_label(filter: &str) -> String { if filter.is_empty() { String::new() } else { format!(" /{filter}") } }
fn metric_line(label: &str, value: String) -> Line<'static> { Line::from(vec![Span::styled(format!("{label:<15}"), Style::default().fg(DIM)), Span::styled(value, Style::default().fg(CYAN))]) }
fn cmd(value: &str) -> Line<'static> { Line::from(vec![Span::styled("$ ", Style::default().fg(VIOLET)), Span::styled(value.to_owned(), Style::default().fg(CYAN))]) }
