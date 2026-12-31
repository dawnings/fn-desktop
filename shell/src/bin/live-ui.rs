use fn_shell::*;

slint::slint! {export {Channels} from "src/live.slint";}
fn main() -> Result<()> {
    let rows: Vec<Value> = serde_json::from_value(input()?)?;

    let ui = Channels::new()?;

    let mut pos = 0;
    let n = rows.len();
    ui.set_count(n as i32);
    drive(ui, move |ui, action| {
        if let Some(id) = action.get("resume")
            && let Some(i) = rows.iter().position(|r| r["id"] == *id)
        {
            pos = i
        }
        match action.as_str().unwrap_or_default() {
            "Back" | "Home" => {
                request(json!({"op":"exit"}))?;
                return Ok(false);
            }
            "Select" if n > 0 => {
                request(json!({"op":"play","id":rows[pos]["id"]}))?;
                return Ok(true);
            }
            "Up" => pos = shift(pos, -1, n),
            "Down" => pos = shift(pos, 1, n),
            "Left" => pos = shift(pos, -7, n),
            "Right" => pos = shift(pos, 7, n),
            _ => {}
        }
        let start = (pos / 7) * 7;
        let names = rows
            .iter()
            .skip(start)
            .take(7)
            .map(|v| text(v, "title").into())
            .collect::<Vec<_>>();
        ui.set_names(std::rc::Rc::new(slint::VecModel::from(names)).into());
        ui.set_offset(start as i32);
        ui.set_selected(pos as i32);
        if let Some(e) = rows.get(pos) {
            ui.set_title_text(text(e, "title").into());
            ui.set_group(text(e, "group").into())
        } else {
            ui.set_title_text("暂无频道".into());
            ui.set_group("请在管理页导入 M3U".into())
        }
        request(json!({"op":"ready"}))?;
        Ok(true)
    })
}
