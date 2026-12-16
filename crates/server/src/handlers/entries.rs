//! Páginas de los registros: ver y borrar cualquiera, abrir los formularios del panel.

use askama::Template;
use axum::extract::{Multipart, Path, Query, State};
use axum::http::header;
use axum::response::{IntoResponse, Redirect, Response};
use axum_extra::extract::CookieJar;
use chrono::{DateTime, NaiveDateTime, Utc};
use mantalia_core::checklist;
use mantalia_core::odometer::{self, OdometerProblem};
use mantalia_core::permissions::Action;
use mantalia_core::units::DistanceUnit;
use uuid::Uuid;

use super::{done, render, PANEL};
use crate::auth::Ctx;
use crate::error::{AppError, AppResult};
use crate::fmt::Fmt;
use crate::forms::{self, FormErrors, FormValues, Upload};
use crate::models::attachment::{self, AttachmentRow};
use crate::models::entry::{self, Entry, EntryKind};
use crate::models::vehicle::VehicleBrief;
use crate::views::{self, InsightView};
use crate::{stats, AppState};

// ---------------------------------------------------------------------------
// Elegir el tipo de registro
// ---------------------------------------------------------------------------

pub struct KindTile {
    pub kind: &'static str,
    pub label: &'static str,
    pub hint: &'static str,
}

#[derive(Template)]
#[template(path = "entries/choose.html")]
struct ChoosePage {
    ctx: Ctx,
    nav: &'static str,
    kinds: Vec<KindTile>,
}

pub async fn choose_kind(ctx: Ctx) -> AppResult<Response> {
    let kinds: Vec<KindTile> = EntryKind::ALL
        .into_iter()
        .filter(|k| ctx.can(k.module(), Action::Create))
        .map(|k| KindTile { kind: k.as_str(), label: k.label(), hint: k.hint() })
        .collect();
    if kinds.is_empty() {
        return Err(AppError::Forbidden);
    }
    Ok(render(&ChoosePage { ctx, nav: "history", kinds })?.into_response())
}

// ---------------------------------------------------------------------------
// Formulario
// ---------------------------------------------------------------------------

pub struct FileView {
    pub id: String,
    pub name: String,
    pub size: String,
    pub is_image: bool,
}

pub const CARGO_TYPES: [(&str, &str); 12] = [
    ("general", "Carga general"),
    ("bulk", "Granel"),
    ("liquid", "Líquidos"),
    ("refrigerated", "Refrigerada"),
    ("dangerous", "Peligrosa"),
    ("livestock", "Animales vivos"),
    ("vehicles", "Vehículos"),
    ("container", "Contenedores"),
    ("construction", "Materiales de construcción"),
    ("agricultural", "Productos agrícolas"),
    ("moving", "Mudanza"),
    ("parcels", "Paquetes"),
];

pub const CARGO_UNITS: [(&str, &str); 11] = [
    ("kg", "kg"),
    ("t", "t"),
    ("l", "L"),
    ("m3", "m³"),
    ("unit", "unidades"),
    ("box", "cajas"),
    ("pallet", "pallets"),
    ("sack", "sacos"),
    ("big_bag", "big bags"),
    ("container", "contenedores"),
    ("linear_m", "metros lineales"),
];

pub fn cargo_type_label(code: &str) -> &str {
    CARGO_TYPES.iter().find(|(c, _)| *c == code).map(|(_, l)| *l).unwrap_or(code)
}

pub fn cargo_unit_label(code: &str) -> &str {
    CARGO_UNITS.iter().find(|(c, _)| *c == code).map(|(_, l)| *l).unwrap_or(code)
}

fn vehicle_from(ctx: &Ctx, value: &str) -> Option<VehicleBrief> {
    Uuid::parse_str(value).ok().and_then(|id| ctx.vehicles.iter().find(|v| v.id == id).cloned())
}

/// Abre en el panel el formulario de ese tipo de registro.
pub async fn new_page(
    ctx: Ctx,
    Path(kind): Path<String>,
    Query(q): Query<Vec<(String, String)>>,
) -> AppResult<Response> {
    let kind = EntryKind::parse(&kind).ok_or(AppError::NotFound)?;
    ctx.require(kind.module(), Action::Create)?;
    let q = FormValues::new(q);
    let vehicle = vehicle_from(&ctx, q.get("vehicle")).filter(|v| v.active).or_else(|| ctx.current.clone());
    let vehicle = vehicle.filter(|v| v.active).map(|v| format!("&vehicle={}", v.id)).unwrap_or_default();
    Ok(Redirect::to(&format!("{PANEL}?new={}{vehicle}", kind.as_str())).into_response())
}

fn check_visible(ctx: &Ctx, e: &Entry) -> AppResult<()> {
    ctx.vehicle(e.row.vehicle_id)?;
    if let Some(own) = ctx.own_scope() {
        if e.row.member_id != Some(own) && e.row.created_by != Some(own) {
            return Err(AppError::NotFound);
        }
    }
    Ok(())
}

pub async fn edit_page(State(state): State<AppState>, ctx: Ctx, Path(id): Path<Uuid>) -> AppResult<Response> {
    let mut tx = ctx.tx(&state.db).await?;
    let e = entry::get(&mut tx, id).await?;
    tx.commit().await?;
    check_visible(&ctx, &e)?;
    ctx.require(e.kind().module(), Action::Edit)?;
    // El panel solo trabaja con los vehículos activos.
    if !ctx.vehicle(e.row.vehicle_id)?.active {
        return Err(AppError::BadRequest("el vehículo está inactivo. Actívalo para corregir este registro".into()));
    }
    if e.kind() == EntryKind::Route && !e.is_plain_route() {
        return Err(AppError::BadRequest("esta ruta tiene trayecto, carga o valor: se puede ver o borrar, pero ya no se corrige".into()));
    }
    Ok(Redirect::to(&format!("{PANEL}?edit={}&id={id}", e.kind().as_str())).into_response())
}

fn naive_to_local(fmt: &Fmt, t: NaiveDateTime) -> String {
    fmt.datetime(&DateTime::<Utc>::from_naive_utc_and_offset(t, Utc))
}

pub fn odometer_message(fmt: &Fmt, unit: DistanceUnit, err: &odometer::OdometerError) -> String {
    let u = unit.label();
    let mut msg = match &err.problem {
        OdometerProblem::TooLow { min, min_at, .. } => format!(
            "Debe ser al menos {} {u}, porque el {} se registró ese valor.",
            fmt.odo_f(min),
            naive_to_local(fmt, *min_at)
        ),
        OdometerProblem::TooHigh { max, max_at, .. } => format!(
            "Debe ser como máximo {} {u}, porque el {} se registró ese valor.",
            fmt.odo_f(max),
            naive_to_local(fmt, *max_at)
        ),
    };
    if let Some((from, to)) = err.date_window {
        let part = match (from, to) {
            (Some(a), Some(b)) if a == b => format!(" Con este valor, la fecha debería ser {}.", naive_to_local(fmt, a)),
            (Some(a), Some(b)) => format!(" Con este valor, la fecha debería estar entre el {} y el {}.", naive_to_local(fmt, a), naive_to_local(fmt, b)),
            (Some(a), None) => format!(" Con este valor, la fecha debería ser posterior al {}.", naive_to_local(fmt, a)),
            (None, Some(b)) => format!(" Con este valor, la fecha debería ser anterior al {}.", naive_to_local(fmt, b)),
            (None, None) => String::new(),
        };
        msg.push_str(&part);
    }
    msg
}

fn check_uploads(uploads: &[Upload], errors: &mut FormErrors) {
    for u in uploads {
        let ct = effective_type(u);
        if !attachment::ALLOWED.contains(&ct.as_str()) {
            errors.add("files", format!("«{}» no es un tipo de archivo permitido (imágenes, PDF o texto).", u.file_name));
        } else if u.bytes.len() > attachment::MAX_FILE_BYTES {
            errors.add("files", format!("«{}» pesa más de 10 MB.", u.file_name));
        }
    }
}

fn effective_type(u: &Upload) -> String {
    if u.content_type != "application/octet-stream" && !u.content_type.is_empty() {
        return u.content_type.clone();
    }
    let ext = u.file_name.rsplit_once('.').map(|(_, e)| e.to_lowercase()).unwrap_or_default();
    match ext.as_str() {
        "jpg" | "jpeg" => "image/jpeg",
        "png" => "image/png",
        "webp" => "image/webp",
        "gif" => "image/gif",
        "pdf" => "application/pdf",
        "txt" => "text/plain",
        "csv" => "text/csv",
        _ => "application/octet-stream",
    }
    .to_string()
}

fn safe_name(name: &str) -> String {
    let base = name.rsplit(['/', '\\']).next().unwrap_or(name);
    let cleaned: String = base.chars().filter(|c| !c.is_control() && *c != '"').take(120).collect();
    if cleaned.trim().is_empty() { "archivo".into() } else { cleaned }
}

/// Guarda los archivos en disco y en la base. Devuelve las rutas escritas.
async fn store_uploads(
    state: &AppState,
    tx: &mut sqlx::PgConnection,
    ctx: &Ctx,
    entry_id: Uuid,
    uploads: Vec<Upload>,
) -> AppResult<Vec<std::path::PathBuf>> {
    if uploads.is_empty() {
        return Ok(vec![]);
    }
    let used = attachment::used_bytes(&mut *tx).await?;
    let incoming: i64 = uploads.iter().map(|u| u.bytes.len() as i64).sum();
    if used + incoming > ctx.account.storage_quota_bytes {
        return Err(AppError::BadRequest(format!(
            "no hay espacio suficiente: usas {} de {}",
            ctx.fmt.bytes(&used),
            ctx.fmt.bytes(&ctx.account.storage_quota_bytes)
        )));
    }
    let dir = state.config.upload_dir.join(ctx.account.id.to_string());
    tokio::fs::create_dir_all(&dir).await.map_err(anyhow::Error::from)?;
    let mut written = Vec::new();
    for u in uploads {
        let ct = effective_type(&u);
        let ext = u.file_name.rsplit_once('.').map(|(_, e)| e.to_lowercase()).filter(|e| e.len() <= 5 && e.chars().all(|c| c.is_ascii_alphanumeric())).unwrap_or_else(|| "bin".into());
        let file_id = Uuid::now_v7();
        let key = format!("{}/{file_id}.{ext}", ctx.account.id);
        let path = state.config.upload_dir.join(&key);
        tokio::fs::write(&path, &u.bytes).await.map_err(anyhow::Error::from)?;
        written.push(path);
        attachment::insert(&mut *tx, ctx.account.id, entry_id, &safe_name(&u.file_name), &ct, u.bytes.len() as i64, &key, ctx.member.id).await?;
    }
    Ok(written)
}

pub async fn remove_files(state: &AppState, keys: &[String]) {
    for k in keys {
        if k.contains("..") {
            continue;
        }
        let _ = tokio::fs::remove_file(state.config.upload_dir.join(k)).await;
    }
}

pub async fn delete(State(state): State<AppState>, ctx: Ctx, Path(id): Path<Uuid>) -> AppResult<Response> {
    let mut tx = ctx.tx(&state.db).await?;
    let e = entry::get(&mut tx, id).await?;
    check_visible(&ctx, &e)?;
    ctx.require(e.kind().module(), Action::Delete)?;
    let keys = attachment::storage_keys_for_entry(&mut tx, id).await?;
    entry::delete(&mut tx, id).await?;
    tx.commit().await?;
    remove_files(&state, &keys).await;
    Ok(Redirect::to(&format!("{PANEL}historico?done=deleted")).into_response())
}

// ---------------------------------------------------------------------------
// Detalle
// ---------------------------------------------------------------------------

pub struct Detail {
    pub label: String,
    pub value: String,
}

fn d(label: &str, value: impl Into<String>) -> Detail {
    Detail { label: label.to_string(), value: value.into() }
}

pub struct AnswerView {
    pub question: String,
    pub answer: String,
    pub changed: bool,
}

pub struct InstallmentView {
    pub number: i32,
    pub date: String,
    pub amount: String,
    pub past: bool,
}

#[derive(Template)]
#[template(path = "entries/show.html")]
struct ShowPage {
    ctx: Ctx,
    nav: &'static str,
    id: String,
    kind: &'static str,
    kind_label: &'static str,
    title: String,
    amount: String,
    amount_class: &'static str,
    when: String,
    vehicle: String,
    details: Vec<Detail>,
    items: Vec<Detail>,
    lines: Vec<Vec<Detail>>,
    stops: Vec<Detail>,
    installments: Vec<InstallmentView>,
    answers: Vec<AnswerView>,
    files: Vec<FileView>,
    insight: Option<InsightView>,
    notes: String,
    can_edit: bool,
    /// El panel tiene con qué corregirlo.
    can_fix: bool,
    can_delete: bool,
}

pub async fn show(State(state): State<AppState>, ctx: Ctx, Path(id): Path<Uuid>) -> AppResult<Response> {
    let mut tx = ctx.tx(&state.db).await?;
    let e = entry::get(&mut tx, id).await?;
    check_visible(&ctx, &e)?;
    let kind = e.kind();
    ctx.require(kind.module(), Action::View)?;
    let veh = ctx.vehicle(e.row.vehicle_id)?.clone();
    let unit = veh.unit();
    let fmt = &ctx.fmt;
    let r = &e.row;

    let mut details = Vec::new();
    if let Some(o) = r.odometer {
        details.push(d(if kind == EntryKind::Route { "Odómetro inicial" } else { unit.meter_name() }, format!("{} {}", fmt.odo(&o), unit.label())));
    }
    let mut insight = None;
    match kind {
        EntryKind::Refuel => {
            if let Some(p) = &r.place_name {
                details.push(d("Gasolinera", p.clone()));
            }
            if r.missed_previous {
                details.push(d("Repostaje anterior", "No se registró (el consumo se reinicia)"));
            }
            let refuels = entry::list(
                &mut tx,
                &entry::Filter { vehicle_ids: vec![veh.id], kinds: Some(vec!["refuel".into()]), ascending: true, ..Default::default() },
            )
            .await?;
            let refs: Vec<&Entry> = refuels.iter().collect();
            let cycles = stats::cycles_for_vehicle(&refs, unit, fmt);
            insight = views::refuel_insights(&ctx, &cycles, unit).remove(&e.row.id);
        }
        EntryKind::Expense | EntryKind::Service => {
            if let Some(p) = &r.place_name {
                details.push(d("Lugar", p.clone()));
            }
        }
        EntryKind::Income => {
            if let Some(t) = &r.income_type_name {
                details.push(d("Tipo de ingreso", t.clone()));
            }
        }
        EntryKind::Route => {
            for (label, place) in [("Origen", &r.origin_name), ("Destino", &r.destination_name)] {
                if let Some(p) = place {
                    details.push(d(label, p.clone()));
                }
            }
            match (r.ended_at, r.end_odometer) {
                (_, None) => details.push(d("Estado", "En curso")),
                (end, Some(o)) => {
                    details.push(d("Odómetro final", format!("{} {}", fmt.odo(&o), unit.label())));
                    if let Some(dist) = e.route_distance() {
                        details.push(d("Distancia", format!("{} {}", fmt.odo(&dist), unit.label())));
                    }
                    if let Some(t) = end {
                        details.push(d("Llegada", fmt.datetime(&t)));
                        let mins = (t - r.occurred_at).num_minutes();
                        if mins > 0 {
                            details.push(d("Duración", format!("{} h {} min", mins / 60, mins % 60)));
                        }
                    }
                }
            }
            if let Some(rate) = r.rate_per_distance {
                details.push(d(&format!("Valor por {}", unit.label()), fmt.unit_price(&rate)));
            }
            if r.is_freight {
                details.push(d("Flete", "Sí"));
                if let Some(c) = &r.cargo_type {
                    details.push(d("Tipo de carga", cargo_type_label(c).to_string()));
                }
                if let Some(c) = &r.contractor {
                    details.push(d("Contratante", c.clone()));
                }
                if let Some(q) = r.cargo_quantity {
                    details.push(d("Cantidad", format!("{} {}", fmt.qty(&q), r.cargo_unit.as_deref().map(cargo_unit_label).unwrap_or(""))));
                }
                if let Some(w) = r.cargo_weight_kg {
                    details.push(d("Peso", format!("{} kg", fmt.qty(&w))));
                }
                if let Some(vv) = r.cargo_volume_m3 {
                    details.push(d("Volumen", format!("{} m³", fmt.qty(&vv))));
                }
            } else if !r.amount.is_zero() {
                details.push(d("Tipo de valor", "Reembolso (no cuenta como ingreso)"));
            }
        }
        _ => {}
    }
    if let Some(m) = &r.member_name {
        details.push(d("Conductor", m.clone()));
    }
    if let Some(x) = &r.reason_name {
        details.push(d("Motivo", x.clone()));
    }
    if let Some(x) = &r.payment_name {
        details.push(d("Método de pago", x.clone()));
    }
    if !r.discount.is_zero() {
        details.push(d("Descuento", fmt.money(&r.discount)));
    }

    let items = e.items.iter().map(|i| d(&i.type_name, fmt.money(&i.amount))).collect();
    let lines = e
        .lines
        .iter()
        .map(|l| {
            let sym = l.unit().symbol();
            let mut out = vec![
                d("Combustible", l.fuel_name.clone()),
                d("Cantidad", format!("{} {sym}", fmt.qty(&l.quantity))),
                d(&format!("Precio por {sym}"), fmt.unit_price(&l.unit_price)),
                d("Total", fmt.money(&l.total)),
                d("Tanque lleno", if l.full_tank { "Sí" } else { "No (parcial)" }),
            ];
            if let (Some(a), Some(b)) = (l.battery_start_pct, l.battery_end_pct) {
                out.push(d("Batería", format!("{}% → {}%", a.normalize(), b.normalize())));
            }
            if let Some(m) = l.duration_minutes {
                out.push(d("Duración de la carga", format!("{m} min")));
            }
            out
        })
        .collect();
    let stops = e
        .stops
        .iter()
        .map(|s| {
            d(
                s.place_name.as_deref().unwrap_or("Parada"),
                s.odometer.map(|o| format!("{} {}", fmt.odo(&o), unit.label())).unwrap_or_default(),
            )
        })
        .collect();
    let today = fmt.today();
    let installments = e
        .installments
        .iter()
        .map(|i| InstallmentView { number: i.number, date: fmt.date(&i.due_date), amount: fmt.money(&i.amount), past: i.due_date <= today })
        .collect();

    let mut answers = Vec::new();
    if let (Some(q), Some(a)) = (&r.form_snapshot, &r.answers) {
        let previous = match r.form_id {
            Some(fid) => entry::previous_answers(&mut tx, veh.id, fid, r.occurred_at, Some(r.id)).await?,
            None => None,
        };
        let changed = previous.as_ref().map(|p| checklist::changed(&q.0, p, &a.0)).unwrap_or_default();
        for question in &q.0 {
            answers.push(AnswerView {
                question: question.label.clone(),
                answer: a.0.get(&question.id).map(|v| v.join(", ")).unwrap_or_else(|| "—".into()),
                changed: changed.contains(&question.id),
            });
        }
    }
    let files: Vec<FileView> = attachment::for_entry(&mut tx, id)
        .await?
        .into_iter()
        .map(|a: AttachmentRow| FileView { id: a.id.to_string(), size: fmt.bytes(&a.size_bytes), is_image: a.is_image(), name: a.file_name })
        .collect();
    tx.commit().await?;

    let (amount, amount_class) = match kind {
        EntryKind::Income => (fmt.money_signed(&r.amount), "pos"),
        EntryKind::Route if r.is_freight => (fmt.money_signed(&r.amount), "pos"),
        EntryKind::Route if !r.amount.is_zero() => (fmt.money(&r.amount), "muted"),
        EntryKind::Reading | EntryKind::Checklist | EntryKind::Route => (String::new(), ""),
        _ => (fmt.money(&r.amount), "neg"),
    };
    let page = ShowPage {
        nav: "history",
        id: id.to_string(),
        kind: kind.as_str(),
        kind_label: kind.label(),
        title: e.headline(),
        amount,
        amount_class,
        when: fmt.datetime(&r.occurred_at),
        vehicle: veh.display(),
        details,
        items,
        lines,
        stops,
        installments,
        answers,
        files,
        insight,
        notes: r.notes.clone().unwrap_or_default(),
        can_edit: ctx.can(kind.module(), Action::Edit),
        can_fix: kind != EntryKind::Route || e.is_plain_route(),
        can_delete: ctx.can(kind.module(), Action::Delete),
        ctx,
    };
    Ok(render(&page)?.into_response())
}

// ---------------------------------------------------------------------------
// Adjuntos
// ---------------------------------------------------------------------------

pub async fn upload(
    State(state): State<AppState>,
    ctx: Ctx,
    jar: CookieJar,
    Path(id): Path<Uuid>,
    mp: Multipart,
) -> AppResult<Response> {
    add_files(&state, &ctx, id, mp).await?;
    Ok(done(jar, "Archivos agregados.", &format!("/entries/{id}")).into_response())
}

/// Agrega a un registro los archivos de un formulario.
pub async fn add_files(state: &AppState, ctx: &Ctx, id: Uuid, mp: Multipart) -> AppResult<()> {
    let (_, uploads) = forms::read_multipart(mp).await?;
    let mut tx = ctx.tx(&state.db).await?;
    let e = entry::get(&mut tx, id).await?;
    check_visible(ctx, &e)?;
    // Quien registra sin permiso de editar también adjunta el recibo de lo que registró.
    let mine = e.row.created_by == Some(ctx.member.id) && ctx.can(e.kind().module(), Action::Create);
    if !mine {
        ctx.require(e.kind().module(), Action::Edit)?;
    }
    let mut errors = FormErrors::default();
    check_uploads(&uploads, &mut errors);
    if let Some(msg) = errors.fields.values().next() {
        return Err(AppError::BadRequest(msg.trim_end_matches('.').to_string()));
    }
    let written = store_uploads(state, &mut tx, ctx, id, uploads).await?;
    if let Err(err) = tx.commit().await {
        for p in written {
            let _ = tokio::fs::remove_file(p).await;
        }
        return Err(err.into());
    }
    Ok(())
}

async fn visible_attachment(state: &AppState, ctx: &Ctx, id: Uuid) -> AppResult<(AttachmentRow, Entry)> {
    let mut tx = ctx.tx(&state.db).await?;
    let a = attachment::get(&mut tx, id).await?;
    let e = entry::get(&mut tx, a.entry_id).await?;
    tx.commit().await?;
    check_visible(ctx, &e)?;
    ctx.require(e.kind().module(), Action::View)?;
    Ok((a, e))
}

pub async fn download(State(state): State<AppState>, ctx: Ctx, Path(id): Path<Uuid>) -> AppResult<Response> {
    let (a, _) = visible_attachment(&state, &ctx, id).await?;
    if a.storage_key.contains("..") {
        return Err(AppError::NotFound);
    }
    let bytes = tokio::fs::read(state.config.upload_dir.join(&a.storage_key)).await.map_err(|_| AppError::NotFound)?;
    let inline = a.is_image() || a.content_type == "application/pdf";
    let disposition = format!(
        "{}; filename=\"{}\"",
        if inline { "inline" } else { "attachment" },
        a.file_name.replace(|c: char| !c.is_ascii() || c == '"', "_")
    );
    Ok((
        [
            (header::CONTENT_TYPE, a.content_type.clone()),
            (header::CONTENT_DISPOSITION, disposition),
            (header::CACHE_CONTROL, "private, no-cache".to_string()),
        ],
        bytes,
    )
        .into_response())
}

pub async fn delete_attachment(
    State(state): State<AppState>,
    ctx: Ctx,
    jar: CookieJar,
    Path(id): Path<Uuid>,
) -> AppResult<Response> {
    let entry_id = remove_file(&state, &ctx, id).await?;
    Ok(done(jar, "Archivo borrado.", &format!("/entries/{entry_id}")).into_response())
}

/// Borra un adjunto y devuelve el registro al que pertenecía.
pub async fn remove_file(state: &AppState, ctx: &Ctx, id: Uuid) -> AppResult<Uuid> {
    let (a, e) = visible_attachment(state, ctx, id).await?;
    ctx.require(e.kind().module(), Action::Edit)?;
    let mut tx = ctx.tx(&state.db).await?;
    attachment::delete(&mut tx, id).await?;
    tx.commit().await?;
    remove_files(state, &[a.storage_key]).await;
    Ok(e.row.id)
}
