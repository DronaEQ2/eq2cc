using Advanced_Combat_Tracker;
using System; using System.Collections.Generic; using System.Globalization; using System.IO; using System.Reflection; using System.Text; using System.Windows.Forms;
[assembly: System.Reflection.AssemblyVersion("1.0.0.0")]
// How to run it (done on 2026-12-22 with ACT 3.8.5.288, https://advancedcombattracker.com/download.php):
//   1. Unzip ACT into its own folder and start it with -portable, so it keeps its settings there. Its English EQ2 plugin must be switched on.
//   2. Put this file in its Plugins folder and add it in the Plugins tab. ACT compiles it by itself.
//   3. Beside it, write actdump_job.txt with three lines: a COPY of the log, the file to write, the character's name. Start ACT again.
//   4. <file to write>.done appears when it is finished: about 85 s and 2.3 GB of memory for a 247 MB log. Take the add-on out again afterwards.
/// Feeds ACT a log file through its own line reader, with its own settings, and writes every fight it made as one JSON line. Job file: log path, output path, character.
public class ActDump : IActPluginV1 {
    Timer tick; Label status; bool begun; string result; string[] job; string jobFile; int quiet; DateTime t0;
    public void InitPlugin(TabPage page, Label label) {
        status = label; jobFile = Path.Combine(ActGlobals.oFormActMain.PluginGetSelfData(this).pluginFile.DirectoryName, "actdump_job.txt");
        if (!File.Exists(jobFile)) { status.Text = "no job"; return; }
        job = File.ReadAllLines(jobFile); tick = new Timer(); tick.Interval = 4000; tick.Tick += Step; tick.Start(); status.Text = "waiting";
    }
    public void DeInitPlugin() { if (tick != null) tick.Stop(); }
    void Step(object o, EventArgs e) {
        tick.Stop();
        try {
            FormActMain act = ActGlobals.oFormActMain;
            BindingFlags all = BindingFlags.NonPublic | BindingFlags.Public | BindingFlags.Instance;
            if (!begun) {
                // ACT's own "import a log file", from the first line to the last.
                begun = true; t0 = DateTime.Now; act.LogFilePath = job[0]; ActGlobals.charName = job[2];
                typeof(FormActMain).GetField("importStream", all).SetValue(act, new FileStream(job[0], FileMode.Open, FileAccess.Read, FileShare.ReadWrite));
                MethodInfo m = typeof(FormActMain).GetMethod("ImportFile", all, null, new Type[] { typeof(bool), typeof(bool), typeof(DateTime), typeof(DateTime) }, null);
                object r = m.Invoke(act, new object[] { false, false, new DateTime(2000, 1, 1), new DateTime(2090, 1, 1) }); result = Convert.ToString(r); tick.Interval = 2000;
            } else if ((bool)typeof(FormActMain).GetField("importThreadAlive", all).GetValue(act)) { status.Text = "importing"; }
            else if (quiet++ < 2) { }                                       // let it work off what is waiting
            else { act.EndCombat(true); Dump(); File.WriteAllText(job[1] + ".done", "import said " + result + ", zones " + ActGlobals.oFormActMain.ZoneList.Count + ", " + (DateTime.Now - t0).TotalSeconds.ToString("0") + " s"); File.Delete(jobFile); return; }
        } catch (Exception x) { File.WriteAllText(job[1] + ".error", x.ToString()); return; }
        tick.Start();
    }
    static string Q(string s) { StringBuilder b = new StringBuilder("\""); foreach (char c in s ?? "") { if (c == '"' || c == '\\') b.Append('\\').Append(c); else if (c < ' ') b.Append(' '); else b.Append(c); } return b.Append('"').ToString(); }
    static string D(double v) { return double.IsNaN(v) || double.IsInfinity(v) ? "0" : v.ToString("R", CultureInfo.InvariantCulture); }
    static string T(DateTime t) { return t.Year < 2000 || t.Year > 9000 ? "null" : Q(t.ToString("yyyy-MM-ddTHH:mm:ss")); }
    // How many of its lines were "multi attacks".
    static int Multi(AttackType x) { int n = 0; foreach (MasterSwing s in x.Items) if ((s.Special ?? "").Contains("multi")) n++; return n; }
    // Lines that were nothing special. ACT's "Special Attacks Report" shows Multi / Plain as its percentage.
    static int Plain(AttackType x) { int n = 0; foreach (MasterSwing s in x.Items) if (s.Special == "None") n++; return n; }
    void Dump() {
        using (StreamWriter w = new StreamWriter(job[1], false, new UTF8Encoding(false)))
            foreach (ZoneData z in ActGlobals.oFormActMain.ZoneList) for (int i = z.PopulateAll ? 1 : 0; i < z.Items.Count; i++) {
                EncounterData f = z.Items[i]; List<string> people = new List<string>();
                List<CombatantData> allies = f.GetAllies();
                foreach (CombatantData c in f.Items.Values) {
                    List<string> kinds = new List<string>();
                    foreach (KeyValuePair<string, DamageTypeData> k in c.Items) {
                        List<string> ab = new List<string>();
                        foreach (KeyValuePair<string, AttackType> a in k.Value.Items) { AttackType x = a.Value; ab.Add(Q(a.Key) + ":[" + x.Damage + "," + x.Swings + "," + x.Hits + "," + x.CritHits + "," + x.Misses + "," + D(x.Average) + "," + x.MinHit + "," + x.MaxHit + "," + D(x.ToHit) + "," + Multi(x) + "," + Plain(x) + "]"); }
                        kinds.Add(Q(k.Key) + ":{" + string.Join(",", ab.ToArray()) + "}");
                    }
                    people.Add("{\"name\":" + Q(c.Name) + ",\"ally\":" + (allies.Contains(c) ? "true" : "false") + ",\"damage\":" + c.Damage + ",\"healed\":" + c.Healed + ",\"taken\":" + c.DamageTaken + ",\"heals_taken\":" + c.HealsTaken + ",\"dps\":" + D(c.DPS) + ",\"encdps\":" + D(c.EncDPS) + ",\"enchps\":" + D(c.EncHPS) + ",\"cures\":" + c.CureDispels + ",\"deaths\":" + c.Deaths + ",\"kills\":" + c.Kills + ",\"start\":" + T(c.StartTime) + ",\"end\":" + T(c.EndTime) + ",\"secs\":" + D(c.Duration.TotalSeconds) + ",\"kinds\":{" + string.Join(",", kinds.ToArray()) + "}}");
                }
                w.WriteLine("{\"zone\":" + Q(z.ZoneName) + ",\"title\":" + Q(f.Title) + ",\"boss\":" + Q(f.GetStrongestEnemy(job[2])) + ",\"start\":" + T(f.StartTime) + ",\"end\":" + T(f.EndTime) + ",\"secs\":" + D(f.Duration.TotalSeconds) + ",\"success\":" + f.GetEncounterSuccessLevel() + ",\"people\":[" + string.Join(",", people.ToArray()) + "]}");
            }
    }
}
