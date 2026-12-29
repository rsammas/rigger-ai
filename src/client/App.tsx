import { useAgent } from "agents/react";
import { useState, type FormEvent } from "react";
import { SOURCES, type SourceId } from "../shared/sources";
import { BOATS, isScull, type AgentState, type Boat, type Profile, type Recommendation } from "../shared/types";

function workspaceId(): string {
  let id = localStorage.getItem("workspace");
  if (!id) {
    id = crypto.randomUUID();
    localStorage.setItem("workspace", id);
  }
  return id;
}

const num = (v: FormDataEntryValue | null) => (v === null || String(v).trim() === "" ? undefined : Number(v));

function toProfile(data: FormData): Partial<Record<keyof Profile, unknown>> {
  const text = (k: string) => String(data.get(k) ?? "");
  return {
    crewName: text("crewName"),
    boat: text("boat"),
    sex: text("sex"),
    age: text("age"),
    weightClass: text("weightClass"),
    level: text("level"),
    shellMake: text("shellMake"),
    shellModel: text("shellModel"),
    hullMinKg: num(data.get("hullMinKg")),
    hullMaxKg: num(data.get("hullMaxKg")),
    riggerType: text("riggerType"),
    blade: text("blade"),
    current: {
      spread: num(data.get("spread")),
      inboard: num(data.get("inboard")),
      length: num(data.get("length")),
      height: num(data.get("height")),
      pitch: num(data.get("pitch")),
    },
    erg2k: text("erg2k"),
    avgWeightKg: num(data.get("avgWeightKg")),
    technique: text("technique"),
    load: text("load"),
    stroke: text("stroke"),
    fade: data.get("fade") === "on",
    conditions: text("conditions"),
    notes: text("notes"),
  };
}

function Select({ name, label, value, options }: { name: string; label: string; value: string; options: [string, string][] }) {
  return (
    <label>
      {label}
      <select name={name} defaultValue={value}>
        {options.map(([v, text]) => (
          <option key={v} value={v}>{text}</option>
        ))}
      </select>
    </label>
  );
}

function Input({ name, label, value, type = "text", placeholder, required }: {
  name: string; label: string; value?: string | number; type?: string; placeholder?: string; required?: boolean;
}) {
  return (
    <label>
      {label}
      <input name={name} type={type} step={type === "number" ? "any" : undefined} defaultValue={value ?? ""} placeholder={placeholder} required={required} />
    </label>
  );
}

function CrewForm({ profile, busy, onSubmit }: { profile: Profile | null; busy: boolean; onSubmit: (p: unknown) => void }) {
  const [boat, setBoat] = useState<Boat>(profile?.boat ?? "8+");
  const c = profile?.current ?? {};
  return (
    <form
      onSubmit={(e: FormEvent<HTMLFormElement>) => {
        e.preventDefault();
        onSubmit(toProfile(new FormData(e.currentTarget)));
      }}
    >
      <fieldset>
        <legend>Crew</legend>
        <Input name="crewName" label="Crew name" value={profile?.crewName} required />
        <label>
          Boat
          <select name="boat" value={boat} onChange={(e) => setBoat(e.target.value as Boat)}>
            {BOATS.map((b) => <option key={b}>{b}</option>)}
          </select>
        </label>
        <Select name="sex" label="Crew" value={profile?.sex ?? "men"} options={[["men", "Men"], ["women", "Women"]]} />
        <Select name="age" label="Age group" value={profile?.age ?? "open"} options={[["junior", "Junior"], ["open", "Open / collegiate"], ["masters", "Masters"]]} />
        <Select name="weightClass" label="Weight class" value={profile?.weightClass ?? "heavy"} options={[["heavy", "Openweight"], ["light", "Lightweight"]]} />
        <Select name="level" label="Level" value={profile?.level ?? "club"} options={[["club", "Club"], ["national", "National"], ["international", "International"]]} />
      </fieldset>
      <fieldset>
        <legend>Equipment</legend>
        <Input name="shellMake" label="Shell make" value={profile?.shellMake} placeholder="Vespoli" />
        <Input name="shellModel" label="Shell model" value={profile?.shellModel} />
        <Input name="hullMinKg" label="Hull min crew weight (kg)" type="number" value={profile?.hullMinKg} />
        <Input name="hullMaxKg" label="Hull max crew weight (kg)" type="number" value={profile?.hullMaxKg} />
        <Select name="riggerType" label="Rigger" value={profile?.riggerType ?? "unknown"} options={[["wing-bow", "Wing, bow-mounted"], ["wing-stern", "Wing, stern-mounted"], ["side-mounted", "Side-mounted"], ["unknown", "Not sure"]]} />
        <Select name="blade" label="Blade" value={profile?.blade ?? "smoothie"} options={[["comp", "Comp"], ["smoothie", "Smoothie / Big Blade"], ["fat", "Fat blade"]]} />
      </fieldset>
      <fieldset>
        <legend>Current rigging (cm, optional)</legend>
        <Input name="spread" label={isScull(boat) ? "Span" : "Spread"} type="number" value={c.spread} />
        <Input name="inboard" label="Inboard" type="number" value={c.inboard} />
        <Input name="length" label="Oar length" type="number" value={c.length} />
        <Input name="height" label="Height" type="number" value={c.height} />
        <Input name="pitch" label="Pitch (degrees)" type="number" value={c.pitch} />
      </fieldset>
      <fieldset>
        <legend>Strength and what you see</legend>
        <Input name="erg2k" label="2k erg (average, or per seat)" value={profile?.erg2k} placeholder="6:25 or 6:20, 6:28" required />
        <Input name="avgWeightKg" label="Average weight (kg)" type="number" value={profile?.avgWeightKg} />
        <Select name="technique" label="Technique" value={profile?.technique ?? "solid"} options={[["novice", "Novice"], ["developing", "Developing"], ["solid", "Solid"], ["advanced", "Advanced"]]} />
        <Select name="load" label="Load feels" value={profile?.load ?? "ok"} options={[["heavy", "Heavy"], ["ok", "About right"], ["light", "Light / slipping"]]} />
        <Select name="stroke" label="Stroke length" value={profile?.stroke ?? "ok"} options={[["short", "Cannot reach full length"], ["ok", "Fine"], ["long", "Too long to rate up"]]} />
        <Select name="conditions" label="Conditions" value={profile?.conditions ?? "neutral"} options={[["neutral", "Neutral"], ["headwind", "Headwind"], ["tailwind", "Tailwind"]]} />
        <label className="check">
          <input name="fade" type="checkbox" defaultChecked={profile?.fade} /> Fades late in race pieces
        </label>
        <label className="wide">
          Notes
          <textarea name="notes" maxLength={500} defaultValue={profile?.notes} />
        </label>
      </fieldset>
      <button disabled={busy}>Recommend rigging</button>
    </form>
  );
}

function SourceLink({ id }: { id: SourceId }) {
  const s = SOURCES[id];
  return <a href={s.url} target="_blank" rel="noreferrer">{s.author}: {s.title}</a>;
}

function Sources() {
  return (
    <footer>
      <h2>Sources</h2>
      <p className="muted">
        The rigging numbers rest on the work below, restated in our own words. These publishers have not reviewed or endorsed this app.
        Anything marked “app assumption” is this app's own choice.
      </p>
      <ul>
        {(Object.keys(SOURCES) as SourceId[]).map((id) => (
          <li key={id}><SourceLink id={id} />. {SOURCES[id].usedFor}.</li>
        ))}
      </ul>
    </footer>
  );
}

function Result({ rec, explanation, scull }: { rec: Recommendation; explanation: string | null; scull: boolean }) {
  const t = rec.targets;
  const names = { spread: scull ? "Span" : "Spread", inboard: "Inboard", length: "Oar length", height: "Height", pitch: "Pitch" };
  return (
    <section>
      <h2>Recommendation</h2>
      <dl>
        <div><dt>{names.spread}</dt><dd>{t.spread} cm</dd></div>
        <div><dt>Inboard</dt><dd>{t.inboard} cm</dd></div>
        <div><dt>Oar length</dt><dd>{t.length} cm</dd></div>
        <div><dt>Height</dt><dd>{t.height} cm</dd></div>
        <div><dt>Pitch</dt><dd>{t.pitch}</dd></div>
      </dl>
      <p className="muted">
        Pitch can stay anywhere from 2 to 7° unless blade depth is a problem. Outboard {rec.outboard} cm, gearing {rec.gearing}. Crew {rec.crewWatts} W against a {rec.referenceWatts} W reference.
      </p>
      <p className="muted">
        Starting numbers from <SourceLink id={scull ? "nolteScull" : "nolteSweep"} />.
      </p>
      {rec.changes.length > 0 && (
        <table>
          <thead><tr><th>Change in this order</th><th>Now</th><th>Target</th><th>Difference</th></tr></thead>
          <tbody>
            {rec.changes.map((row) => (
              <tr key={row.setting}>
                <td>{names[row.setting]}</td>
                <td>{row.current}</td>
                <td>{row.target}</td>
                <td>{row.delta > 0 ? `+${row.delta}` : row.delta}</td>
              </tr>
            ))}
          </tbody>
        </table>
      )}
      {rec.loadChangePct !== null && <p>Load compared with now: {rec.loadChangePct > 0 ? "+" : ""}{rec.loadChangePct}%</p>}
      {rec.adjustments.length > 0 && (
        <>
          <h3>Why it differs from the baseline</h3>
          <ul>
            {rec.adjustments.map((a) => (
              <li key={a.reason}>
                {a.reason}: {a.effect} <span className="tag">{a.basis}</span>
                {a.sources?.map((id) => <span className="source" key={id}><SourceLink id={id} /></span>)}
              </li>
            ))}
          </ul>
        </>
      )}
      {rec.warnings.length > 0 && (
        <ul className="warnings">{rec.warnings.map((w) => <li key={w}>{w}</li>)}</ul>
      )}
      {explanation && (<><h3>Coach's explanation</h3><p className="pre">{explanation}</p></>)}
    </section>
  );
}

export function App() {
  const [state, setState] = useState<AgentState | null>(null);
  const [connected, setConnected] = useState(false);
  const [error, setError] = useState("");
  const [draft, setDraft] = useState("");
  const [sending, setSending] = useState(false);
  const [formKey, setFormKey] = useState(0);
  const agent = useAgent<AgentState>({
    agent: "RiggingAgent",
    name: workspaceId(),
    onStateUpdate: (next) => setState(next),
    onOpen: () => setConnected(true),
    onClose: () => setConnected(false),
  });

  const call = async (method: string, args: unknown[]) => {
    setError("");
    try {
      await agent.call(method, args);
      return true;
    } catch (e) {
      setError(e instanceof Error ? e.message : String(e));
      return false;
    }
  };

  const send = async (e: FormEvent) => {
    e.preventDefault();
    if (!draft.trim()) return;
    setSending(true);
    if (await call("chat", [draft])) setDraft("");
    setSending(false);
  };

  const busy = !connected || state?.status === "running";

  return (
    <main>
      <header>
        <h1>Rigging Advisor</h1>
        <p className="muted">Starting numbers for your crew. Test on the water and change one thing at a time.</p>
      </header>
      {!connected && <p className="muted">Connecting…</p>}
      {error && <p className="error" role="alert">{error}</p>}
      {state && (
        <div className="columns">
          <div>
            <CrewForm
              key={`${formKey}-${state.runId ?? "new"}`}
              profile={state.profile}
              busy={busy}
              onSubmit={(p) => void call("analyze", [p])}
            />
            <button
              className="link"
              onClick={async () => {
                if (!confirm("Erase this crew, its chat and its history?")) return;
                if (await call("reset", [])) setFormKey((k) => k + 1);
              }}
            >
              Erase memory
            </button>
          </div>
          <div>
            {state.status === "running" && <p role="status">{state.step}…</p>}
            {state.status === "error" && <p className="error">{state.step}</p>}
            {state.recommendation && state.profile && (
              <Result rec={state.recommendation} explanation={state.explanation} scull={isScull(state.profile.boat)} />
            )}
            <section>
              <h2>Ask or update</h2>
              <p className="muted">Try “The load felt heavy today” or “Why is the inboard 114?”</p>
              <div className="chat" aria-live="polite">
                {state.messages.map((m) => <p key={m.id} className={`pre ${m.role}`}>{m.text}</p>)}
              </div>
              <form className="send" onSubmit={send}>
                <input aria-label="Message" value={draft} maxLength={1000} onChange={(e) => setDraft(e.target.value)} />
                <button disabled={busy || sending}>{sending ? "Thinking…" : "Send"}</button>
              </form>
            </section>
            {state.history.length > 0 && (
              <section>
                <h2>History</h2>
                <ul>
                  {state.history.map((h) => (
                    <li key={h.id}>
                      {new Date(h.at).toLocaleString()}: {h.crewName} ({h.boat}) spread {h.spread}, inboard {h.inboard}, length {h.length}
                    </li>
                  ))}
                </ul>
              </section>
            )}
          </div>
        </div>
      )}
      <Sources />
    </main>
  );
}
