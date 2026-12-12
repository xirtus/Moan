//! Self-contained Interactive HTML Canvas Exporter for Moan Studio.
//!
//! Produces a standalone dark Catppuccin Mocha HTML document ("Moan Session & Mix Canvas")
//! compatible with Spread Eagle / x9 `xp://` addressing, embedding structured session JSON
//! inside `<script id="moan-canvas-data" type="application/json">`.

use crate::model::{Project, Track, TrackKind};
use serde_json::json;
use std::io;
use std::path::Path;

/// Default studio sample rate used when exporting headlessly without an open audio device.
pub const DEFAULT_SAMPLE_RATE_HZ: u32 = 48_000;

/// Convert a project name into a URL/URI-safe lowercase slug for `xp://local/moan/<slug>`.
pub fn slugify(name: &str) -> String {
    let mut out = String::with_capacity(name.len());
    let mut prev_dash = false;
    for ch in name.chars() {
        if ch.is_ascii_alphanumeric() {
            out.push(ch.to_ascii_lowercase());
            prev_dash = false;
        } else if !prev_dash && !out.is_empty() {
            out.push('-');
            prev_dash = true;
        }
    }
    while out.ends_with('-') {
        out.pop();
    }
    if out.is_empty() {
        "untitled".to_string()
    } else {
        out
    }
}

fn escape_html(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    for ch in s.chars() {
        match ch {
            '&' => out.push_str("&amp;"),
            '<' => out.push_str("&lt;"),
            '>' => out.push_str("&gt;"),
            '"' => out.push_str("&quot;"),
            '\'' => out.push_str("&#39;"),
            _ => out.push(ch),
        }
    }
    out
}

/// Prevent `</script>` or HTML comment sequences inside an embedded JSON `<script>` tag.
fn safe_json_script(value: &serde_json::Value) -> String {
    let raw = serde_json::to_string_pretty(value).unwrap_or_else(|_| "{}".to_string());
    raw.replace("</", "<\\/")
        .replace("<!--", "<\\!--")
}

fn track_kind_label(kind: TrackKind) -> &'static str {
    match kind {
        TrackKind::Instrument => "Instrument",
        TrackKind::Audio => "Audio",
        TrackKind::Drummer => "Drummer",
        TrackKind::Bus => "Bus",
        TrackKind::Output => "Output",
        TrackKind::Aux => "Aux",
        TrackKind::Folder => "Folder",
        TrackKind::Vca => "VCA",
        TrackKind::ExternalMidi => "External MIDI",
    }
}

fn track_kind_filter_group(kind: TrackKind) -> &'static str {
    match kind {
        TrackKind::Instrument => "instrument",
        TrackKind::Audio => "audio",
        TrackKind::Drummer => "drummer",
        TrackKind::Bus | TrackKind::Aux | TrackKind::Output => "bus",
        TrackKind::Folder | TrackKind::Vca => "structure",
        TrackKind::ExternalMidi => "midi",
    }
}

fn track_kind_badge_class(kind: TrackKind) -> &'static str {
    match kind {
        TrackKind::Instrument => "badge-green",
        TrackKind::Audio => "badge-blue",
        TrackKind::Drummer => "badge-peach",
        TrackKind::Bus | TrackKind::Aux | TrackKind::Output => "badge-mauve",
        TrackKind::Folder | TrackKind::Vca => "badge-yellow",
        TrackKind::ExternalMidi => "badge-teal",
    }
}

fn format_routing(track: &Track) -> String {
    if matches!(track.kind, TrackKind::Aux) && track.aux_bus > 0 {
        format!("Bus {} -> {}", track.aux_bus, output_label(track.output))
    } else if matches!(track.kind, TrackKind::Folder | TrackKind::Vca) {
        "—".to_string()
    } else {
        output_label(track.output)
    }
}

fn output_label(output: u16) -> String {
    if output == 0 {
        "Stereo Out".to_string()
    } else {
        format!("Bus {output}")
    }
}

fn format_pan(pan: f32) -> String {
    if pan.abs() < 0.01 {
        "C".to_string()
    } else if pan < 0.0 {
        format!("L{:.0}", (-pan * 64.0).round())
    } else {
        format!("R{:.0}", (pan * 64.0).round())
    }
}

fn color_hex(c: egui::Color32) -> String {
    format!("#{:02x}{:02x}{:02x}", c.r(), c.g(), c.b())
}

fn smpte_label(rate: prowave_engine::SmpteRate) -> String {
    format!("{rate:?}")
}

/// Build the structured JSON payload embedded in `<script id="moan-canvas-data">`.
pub fn build_canvas_json(project: &Project, sample_rate_hz: u32) -> serde_json::Value {
    let slug = slugify(&project.name);
    let xp_uri = format!("xp://local/moan/{slug}");

    let tracks_json: Vec<serde_json::Value> = project
        .tracks
        .iter()
        .enumerate()
        .map(|(idx, t)| {
            let total_notes: usize = t.regions.iter().map(|r| r.notes.len()).sum();
            let total_bars: f32 = t.regions.iter().map(|r| r.len_bars).sum();
            let audio_regions = t.regions.iter().filter(|r| r.audio.is_some()).count();
            let insert_names: Vec<String> =
                t.inserts.iter().map(|i| i.name().to_string()).collect();
            json!({
                "index": idx + 1,
                "name": t.name,
                "kind": track_kind_label(t.kind),
                "filter_group": track_kind_filter_group(t.kind),
                "color": color_hex(t.color),
                "indent": t.indent,
                "summing_stack": t.summing_stack,
                "freeze_mode": t.freeze_mode.as_str(),
                "frozen": t.frozen,
                "routing": format_routing(t),
                "output_bus": t.output,
                "aux_bus": t.aux_bus,
                "volume_db": (t.volume_db * 10.0).round() / 10.0,
                "pan": (t.pan * 100.0).round() / 100.0,
                "pan_label": format_pan(t.pan),
                "mute": t.mute,
                "solo": t.solo,
                "rec": t.rec,
                "instrument": t.instrument,
                "inserts": insert_names,
                "sends_count": t.sends.len(),
                "regions_count": t.regions.len(),
                "audio_regions": audio_regions,
                "notes_count": total_notes,
                "total_bars": (total_bars * 100.0).round() / 100.0,
            })
        })
        .collect();

    let markers_json: Vec<serde_json::Value> = project
        .markers
        .iter()
        .map(|m| {
            json!({
                "name": m.name,
                "beat": m.beat,
            })
        })
        .collect();

    let total_regions: usize = project.tracks.iter().map(|t| t.regions.len()).sum();
    let total_notes: usize = project
        .tracks
        .iter()
        .flat_map(|t| t.regions.iter())
        .map(|r| r.notes.len())
        .sum();
    let bus_aux_count = project
        .tracks
        .iter()
        .filter(|t| matches!(t.kind, TrackKind::Bus | TrackKind::Aux | TrackKind::Output))
        .count();

    json!({
        "schema": "moan.session.canvas/v1",
        "app": "Moan Studio",
        "version": env!("CARGO_PKG_VERSION"),
        "xp_uri": xp_uri,
        "slug": slug,
        "project": {
            "name": project.name,
            "bpm": project.tempo,
            "time_signature": format!("{}/{}", project.sig.0, project.sig.1),
            "key": project.key,
            "sample_rate_hz": sample_rate_hz,
            "tuning_hz": project.tuning_hz,
            "smpte_rate": smpte_label(project.smpte_rate),
            "master_volume_db": (project.master_vol * 10.0).round() / 10.0,
            "master_inserts": project.master_inserts.iter().map(|i| i.name().to_string()).collect::<Vec<_>>(),
            "cycle_enabled": project.cycle,
            "cycle_start_beats": project.cycle_start,
            "cycle_end_beats": project.cycle_end,
        },
        "summary": {
            "track_count": project.tracks.len(),
            "bus_aux_count": bus_aux_count,
            "region_count": total_regions,
            "note_count": total_notes,
            "marker_count": project.markers.len(),
            "mix_group_count": project.groups.len(),
        },
        "tracks": tracks_json,
        "markers": markers_json,
    })
}

/// Render a self-contained dark Catppuccin Mocha HTML Canvas document for a Moan project.
pub fn render_canvas_html(project: &Project, sample_rate_hz: u32) -> String {
    let payload = build_canvas_json(project, sample_rate_hz);
    let json_block = safe_json_script(&payload);
    let slug = slugify(&project.name);
    let xp_uri = format!("xp://local/moan/{slug}");
    let title_esc = escape_html(&project.name);
    let uri_esc = escape_html(&xp_uri);
    let key_esc = escape_html(project.key);
    let smpte_esc = escape_html(&smpte_label(project.smpte_rate));

    let total_tracks = project.tracks.len();
    let bus_aux_count = project
        .tracks
        .iter()
        .filter(|t| matches!(t.kind, TrackKind::Bus | TrackKind::Aux | TrackKind::Output))
        .count();
    let total_regions: usize = project.tracks.iter().map(|t| t.regions.len()).sum();
    let total_notes: usize = project
        .tracks
        .iter()
        .flat_map(|t| t.regions.iter())
        .map(|r| r.notes.len())
        .sum();
    let master_inserts_count = project.master_inserts.len();

    let mut rows_html = String::new();
    for (idx, t) in project.tracks.iter().enumerate() {
        let swatch = color_hex(t.color);
        let name_esc = escape_html(&t.name);
        let kind_label = track_kind_label(t.kind);
        let filter_group = track_kind_filter_group(t.kind);
        let badge_cls = track_kind_badge_class(t.kind);
        let routing_esc = escape_html(&format_routing(t));
        let pan_label = format_pan(t.pan);
        let vol_pct = (((t.volume_db + 60.0) / 66.0).clamp(0.0, 1.0) * 100.0).round() as u32;
        let indent_px = (t.indent as usize) * 16;

        let mut flags = String::new();
        if t.mute {
            flags.push_str(r#"<span class="flag flag-mute">M</span>"#);
        }
        if t.solo {
            flags.push_str(r#"<span class="flag flag-solo">S</span>"#);
        }
        if t.rec {
            flags.push_str(r#"<span class="flag flag-rec">R</span>"#);
        }
        if flags.is_empty() {
            flags.push_str(r#"<span class="muted">—</span>"#);
        }

        let inserts_text = if t.inserts.is_empty() {
            "—".to_string()
        } else {
            let names: Vec<String> = t.inserts.iter().map(|i| escape_html(i.name())).collect();
            names.join(", ")
        };

        let region_count = t.regions.len();
        let total_bars: f32 = t.regions.iter().map(|r| r.len_bars).sum();
        let stems_summary = if region_count == 0 {
            "—".to_string()
        } else {
            format!("{region_count} ({total_bars:.1} bars)")
        };

        let search_blob = escape_html(&format!(
            "{} {} {} {}",
            t.name.to_lowercase(),
            kind_label.to_lowercase(),
            format_routing(t).to_lowercase(),
            t.inserts
                .iter()
                .map(|i| i.name().to_lowercase())
                .collect::<Vec<_>>()
                .join(" ")
        ));

        rows_html.push_str(&format!(
            r#"<tr data-kind="{filter_group}" data-search="{search_blob}">
  <td class="num">{num}</td>
  <td>
    <div class="track-name" style="padding-left:{indent_px}px">
      <span class="swatch" style="background:{swatch}"></span>
      <span>{name_esc}</span>
    </div>
  </td>
  <td><span class="badge {badge_cls}">{kind_label}</span></td>
  <td class="mono">{routing_esc}</td>
  <td>
    <div class="meter-cell">
      <div class="meter-bar"><div class="meter-fill" style="width:{vol_pct}%"></div></div>
      <span class="mono">{vol:+.1} dB</span>
    </div>
  </td>
  <td class="mono">{pan_label}</td>
  <td>{flags}</td>
  <td class="inserts-col">{inserts_text}</td>
  <td class="mono">{stems_summary}</td>
</tr>
"#,
            num = idx + 1,
            vol = t.volume_db,
        ));
    }

    let markers_html = if project.markers.is_empty() {
        r#"<p class="muted">No arrangement markers defined in this session.</p>"#.to_string()
    } else {
        let mut pills = String::from(r#"<div class="marker-strip">"#);
        for m in &project.markers {
            pills.push_str(&format!(
                r#"<span class="marker-pill"><strong>{}</strong> <span class="mono">beat {:.1}</span></span>"#,
                escape_html(&m.name),
                m.beat
            ));
        }
        pills.push_str("</div>");
        pills
    };

    format!(
        r#"<!DOCTYPE html>
<html lang="en">
<head>
<meta charset="utf-8">
<meta name="viewport" content="width=device-width, initial-scale=1">
<title>{title_esc} — Moan Session &amp; Mix Canvas</title>
<style>
  :root {{
    --base: #1e1e2e;
    --mantle: #181825;
    --crust: #11111b;
    --surface0: #313244;
    --surface1: #45475a;
    --surface2: #585b70;
    --text: #cdd6f4;
    --subtext0: #a6adc8;
    --subtext1: #bac2de;
    --mauve: #cba6f7;
    --blue: #89b4fa;
    --green: #a6e3a1;
    --yellow: #f9e2af;
    --peach: #fab387;
    --red: #f38ba8;
    --teal: #94e2d5;
  }}
  * {{ box-sizing: border-box; }}
  body {{
    margin: 0;
    padding: 24px;
    background: var(--base);
    color: var(--text);
    font-family: ui-sans-serif, -apple-system, BlinkMacSystemFont, "Segoe UI", Roboto, sans-serif;
    line-height: 1.5;
  }}
  .wrap {{ max-width: 1280px; margin: 0 auto; }}
  header {{
    display: flex;
    flex-wrap: wrap;
    justify-content: space-between;
    align-items: flex-start;
    gap: 16px;
    padding: 20px 24px;
    background: var(--mantle);
    border: 1px solid var(--surface0);
    border-radius: 14px;
    margin-bottom: 20px;
  }}
  .brand {{
    font-size: 12px;
    text-transform: uppercase;
    letter-spacing: 0.1em;
    color: var(--mauve);
    font-weight: 700;
  }}
  h1 {{ margin: 4px 0 8px; font-size: 26px; font-weight: 700; }}
  .meta-row {{ display: flex; flex-wrap: wrap; gap: 10px; font-size: 13px; color: var(--subtext1); }}
  .meta-chip {{
    background: var(--surface0);
    padding: 4px 10px;
    border-radius: 999px;
    font-family: ui-monospace, SFMono-Regular, Menlo, monospace;
  }}
  .uri-badge {{
    display: inline-flex;
    align-items: center;
    gap: 8px;
    background: var(--crust);
    border: 1px solid var(--mauve);
    color: var(--mauve);
    padding: 8px 14px;
    border-radius: 10px;
    font-family: ui-monospace, SFMono-Regular, Menlo, monospace;
    font-size: 13px;
    cursor: pointer;
  }}
  .uri-badge:hover {{ background: var(--surface0); }}
  .kpi-grid {{
    display: grid;
    grid-template-columns: repeat(auto-fit, minmax(180px, 1fr));
    gap: 14px;
    margin-bottom: 20px;
  }}
  .kpi {{
    background: var(--mantle);
    border: 1px solid var(--surface0);
    border-radius: 12px;
    padding: 16px 18px;
  }}
  .kpi-label {{ font-size: 12px; color: var(--subtext0); text-transform: uppercase; letter-spacing: 0.06em; }}
  .kpi-value {{ font-size: 26px; font-weight: 700; margin-top: 4px; color: var(--text); }}
  .panel {{
    background: var(--mantle);
    border: 1px solid var(--surface0);
    border-radius: 14px;
    padding: 18px 20px;
    margin-bottom: 20px;
  }}
  .panel-head {{
    display: flex;
    flex-wrap: wrap;
    justify-content: space-between;
    align-items: center;
    gap: 12px;
    margin-bottom: 14px;
  }}
  .panel h2 {{ margin: 0; font-size: 16px; color: var(--subtext1); }}
  .controls {{ display: flex; flex-wrap: wrap; gap: 8px; align-items: center; }}
  .filter-btn {{
    background: var(--surface0);
    color: var(--subtext1);
    border: 1px solid var(--surface1);
    border-radius: 8px;
    padding: 5px 10px;
    font-size: 12px;
    cursor: pointer;
  }}
  .filter-btn.active {{
    background: var(--mauve);
    color: var(--crust);
    border-color: var(--mauve);
    font-weight: 700;
  }}
  .search-input {{
    background: var(--crust);
    color: var(--text);
    border: 1px solid var(--surface1);
    border-radius: 8px;
    padding: 6px 10px;
    font-size: 13px;
    min-width: 200px;
  }}
  .table-wrap {{ overflow-x: auto; }}
  table {{ width: 100%; border-collapse: collapse; font-size: 13px; }}
  th, td {{ text-align: left; padding: 10px 12px; border-bottom: 1px solid var(--surface0); }}
  th {{ color: var(--subtext0); font-size: 11px; text-transform: uppercase; letter-spacing: 0.06em; }}
  tr:hover td {{ background: rgba(49, 50, 68, 0.45); }}
  .num {{ color: var(--subtext0); font-family: ui-monospace, SFMono-Regular, Menlo, monospace; width: 36px; }}
  .mono {{ font-family: ui-monospace, SFMono-Regular, Menlo, monospace; }}
  .muted {{ color: var(--subtext0); }}
  .track-name {{ display: flex; align-items: center; gap: 8px; font-weight: 600; }}
  .swatch {{ width: 10px; height: 10px; border-radius: 3px; flex: 0 0 auto; }}
  .badge {{
    display: inline-block;
    padding: 2px 8px;
    border-radius: 999px;
    font-size: 11px;
    font-weight: 600;
  }}
  .badge-green {{ background: rgba(166, 227, 161, 0.16); color: var(--green); }}
  .badge-blue {{ background: rgba(137, 180, 250, 0.16); color: var(--blue); }}
  .badge-peach {{ background: rgba(250, 179, 135, 0.16); color: var(--peach); }}
  .badge-mauve {{ background: rgba(203, 166, 247, 0.16); color: var(--mauve); }}
  .badge-yellow {{ background: rgba(249, 226, 175, 0.16); color: var(--yellow); }}
  .badge-teal {{ background: rgba(148, 226, 213, 0.16); color: var(--teal); }}
  .meter-cell {{ display: flex; align-items: center; gap: 8px; }}
  .meter-bar {{ width: 72px; height: 6px; background: var(--surface0); border-radius: 999px; overflow: hidden; }}
  .meter-fill {{ height: 100%; background: linear-gradient(90deg, var(--green), var(--yellow), var(--red)); }}
  .flag {{
    display: inline-block;
    width: 20px;
    height: 20px;
    line-height: 20px;
    text-align: center;
    border-radius: 4px;
    font-size: 11px;
    font-weight: 700;
    margin-right: 4px;
  }}
  .flag-mute {{ background: var(--blue); color: var(--crust); }}
  .flag-solo {{ background: var(--yellow); color: var(--crust); }}
  .flag-rec {{ background: var(--red); color: var(--crust); }}
  .inserts-col {{ max-width: 240px; color: var(--subtext1); }}
  .marker-strip {{ display: flex; flex-wrap: wrap; gap: 8px; }}
  .marker-pill {{
    background: var(--surface0);
    border: 1px solid var(--surface1);
    border-radius: 8px;
    padding: 6px 10px;
    font-size: 12px;
  }}
  footer {{ text-align: center; font-size: 12px; color: var(--subtext0); margin-top: 16px; }}
</style>
</head>
<body>
<div class="wrap">
  <header>
    <div>
      <div class="brand">Moan Studio &bull; Session &amp; Mix Canvas</div>
      <h1>{title_esc}</h1>
      <div class="meta-row">
        <span class="meta-chip">{bpm:.1} BPM</span>
        <span class="meta-chip">{sig_num}/{sig_den}</span>
        <span class="meta-chip">Key: {key_esc}</span>
        <span class="meta-chip">{sample_rate_hz} Hz</span>
        <span class="meta-chip">A4 {tuning:.1} Hz</span>
        <span class="meta-chip">SMPTE {smpte_esc}</span>
        <span class="meta-chip">Master {master_vol:+.1} dB</span>
      </div>
    </div>
    <button class="uri-badge" type="button" data-xp-uri="{uri_esc}" onclick="copyUri(this)" title="Copy Spread Eagle / x9 URI">
      <span>{uri_esc}</span>
    </button>
  </header>

  <section class="kpi-grid">
    <div class="kpi"><div class="kpi-label">Tracks</div><div class="kpi-value">{total_tracks}</div></div>
    <div class="kpi"><div class="kpi-label">Buses &amp; Aux</div><div class="kpi-value">{bus_aux_count}</div></div>
    <div class="kpi"><div class="kpi-label">Regions / Stems</div><div class="kpi-value">{total_regions}</div></div>
    <div class="kpi"><div class="kpi-label">MIDI Notes</div><div class="kpi-value">{total_notes}</div></div>
    <div class="kpi"><div class="kpi-label">Master Inserts</div><div class="kpi-value">{master_inserts_count}</div></div>
  </section>

  <section class="panel">
    <div class="panel-head">
      <h2>Tracks, Buses &amp; Stems</h2>
      <div class="controls">
        <button class="filter-btn active" type="button" data-filter="all">All</button>
        <button class="filter-btn" type="button" data-filter="instrument">Instrument</button>
        <button class="filter-btn" type="button" data-filter="audio">Audio</button>
        <button class="filter-btn" type="button" data-filter="drummer">Drummer</button>
        <button class="filter-btn" type="button" data-filter="bus">Bus/Aux</button>
        <button class="filter-btn" type="button" data-filter="midi">MIDI</button>
        <input class="search-input" id="track-search" type="search" placeholder="Filter tracks, buses, inserts...">
      </div>
    </div>
    <div class="table-wrap">
      <table id="tracks-table">
        <thead>
          <tr>
            <th>#</th>
            <th>Track</th>
            <th>Kind</th>
            <th>Routing</th>
            <th>Level</th>
            <th>Pan</th>
            <th>State</th>
            <th>Inserts</th>
            <th>Regions / Stems</th>
          </tr>
        </thead>
        <tbody>
{rows_html}        </tbody>
      </table>
    </div>
  </section>

  <section class="panel">
    <div class="panel-head"><h2>Arrangement Markers</h2></div>
    {markers_html}
  </section>

  <footer>Exported by Moan Studio v{version} &bull; Spread Eagle / x9 Interactive Canvas &bull; Catppuccin Mocha</footer>
</div>

<script id="moan-canvas-data" type="application/json">
{json_block}
</script>
<script>
function copyUri(btn) {{
  const uri = btn.getAttribute('data-xp-uri');
  if (navigator.clipboard && uri) {{
    navigator.clipboard.writeText(uri).catch(() => {{}});
  }}
}}
(() => {{
  let activeKind = 'all';
  const search = document.getElementById('track-search');
  const rows = Array.from(document.querySelectorAll('#tracks-table tbody tr'));
  const buttons = Array.from(document.querySelectorAll('.filter-btn'));
  function applyFilters() {{
    const q = (search ? search.value : '').trim().toLowerCase();
    for (const row of rows) {{
      const kindOk = activeKind === 'all' || row.dataset.kind === activeKind;
      const textOk = !q || (row.dataset.search || '').includes(q);
      row.style.display = (kindOk && textOk) ? '' : 'none';
    }}
  }}
  for (const btn of buttons) {{
    btn.addEventListener('click', () => {{
      activeKind = btn.dataset.filter || 'all';
      for (const b of buttons) b.classList.toggle('active', b === btn);
      applyFilters();
    }});
  }}
  if (search) search.addEventListener('input', applyFilters);
}})();
</script>
</body>
</html>
"#,
        bpm = project.tempo,
        sig_num = project.sig.0,
        sig_den = project.sig.1,
        tuning = project.tuning_hz,
        master_vol = project.master_vol,
        version = env!("CARGO_PKG_VERSION"),
    )
}

/// Export the Moan Session & Mix Canvas HTML to `path`.
pub fn export_canvas_to_file(project: &Project, sample_rate_hz: u32, path: &Path) -> io::Result<()> {
    if let Some(parent) = path.parent() {
        if !parent.as_os_str().is_empty() {
            std::fs::create_dir_all(parent)?;
        }
    }
    let html = render_canvas_html(project, sample_rate_hz);
    std::fs::write(path, html)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn extract_embedded_json(html: &str) -> serde_json::Value {
        let marker = r#"<script id="moan-canvas-data" type="application/json">"#;
        let start = html.find(marker).expect("embedded JSON script tag missing") + marker.len();
        let rest = &html[start..];
        let end = rest.find("</script>").expect("closing script tag missing");
        let raw = rest[..end].trim().replace("<\\/", "</");
        serde_json::from_str(&raw).expect("embedded JSON must be valid")
    }

    #[test]
    fn slugify_normalizes_project_names() {
        assert_eq!(slugify("Midnight Synth Mix 01"), "midnight-synth-mix-01");
        assert_eq!(slugify("  !!!  "), "untitled");
    }

    #[test]
    fn export_demo_project_produces_valid_html() {
        let mut project = Project::demo();
        project.name = "Midnight <Mix> & Stems".to_string();
        let html = render_canvas_html(&project, 48_000);

        assert!(html.starts_with("<!DOCTYPE html>"));
        assert!(html.contains("Moan Session &amp; Mix Canvas"));
        assert!(html.contains("#1e1e2e"));
        assert!(html.contains("xp://local/moan/midnight-mix-stems"));
        assert!(html.contains("48000 Hz"));
        assert!(html.contains("Midnight &lt;Mix&gt; &amp; Stems"));
        assert!(html.contains(r#"<script id="moan-canvas-data" type="application/json">"#));

        let data = extract_embedded_json(&html);
        assert_eq!(data["schema"], "moan.session.canvas/v1");
        assert_eq!(data["xp_uri"], "xp://local/moan/midnight-mix-stems");
        assert_eq!(data["project"]["sample_rate_hz"], 48_000);
        assert_eq!(
            data["tracks"].as_array().map(|a| a.len()),
            Some(project.tracks.len())
        );
    }

    #[test]
    fn export_canvas_to_file_writes_html() {
        let dir = tempfile::tempdir().expect("tempdir");
        let out = dir.path().join("session-canvas.html");
        let project = Project::demo();
        export_canvas_to_file(&project, DEFAULT_SAMPLE_RATE_HZ, &out).expect("write html");
        let written = std::fs::read_to_string(&out).expect("read html");
        assert!(written.contains("<!DOCTYPE html>"));
        assert!(written.contains("moan-canvas-data"));
    }
}
