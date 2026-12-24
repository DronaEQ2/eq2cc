# powershell.exe -File tools/check_act_share.ps1 "<Advanced Combat Tracker.exe>" <shares.tsv> <result.txt>
# Lets ACT's own code read our lines for the chat, then tries the pattern it made of them on real lines of the log: its own, and those of all the others.
# ACT is not started and nothing of it is changed. The lines come from: target/release/examples/shares <log> > shares.tsv
param($exe,$tsv,$out)
$a=[Reflection.Assembly]::LoadFrom($exe); $N=[Reflection.BindingFlags]'Public,NonPublic,Static,Instance'
$FT=$a.GetType('Advanced_Combat_Tracker.FormActMain'); $f=[Runtime.Serialization.FormatterServices]::GetUninitializedObject($FT)
$a.GetType('Advanced_Combat_Tracker.ActGlobals').GetFields($N)|?{$_.FieldType -eq $FT}|%{$_.SetValue($null,$f)}
foreach($fl in $FT.GetFields($N)){ if(!$fl.IsStatic -and $fl.FieldType.IsGenericType -and $fl.FieldType.Name -match 'SortedList|Dictionary|List'){ try{ $fl.SetValue($f,[Activator]::CreateInstance($fl.FieldType)) }catch{} } }
$tf=[Runtime.Serialization.FormatterServices]::GetUninitializedObject($a.GetType("Advanced_Combat_Tracker.FormSpellTimers")); $a.GetType("Advanced_Combat_Tracker.ActGlobals").GetFields($N)|?{$_.FieldType.Name -eq "FormSpellTimers"}|%{$_.SetValue($null,$tf)}; foreach($fl in $tf.GetType().GetFields($N)){ if(!$fl.IsStatic -and $fl.FieldType.IsGenericType){ try{ $fl.SetValue($tf,[Activator]::CreateInstance($fl.FieldType)) }catch{} } }
[Console]::SetOut([IO.TextWriter]::Null)
$chat=[regex]'^\(.{36}\] \\aPC -?\d+ [^:]+:(?<player>[^\\]+)\\/a [^"]+"(?<xml><(?<type>\w+) .+/>)"'
$toT=$FT.GetMethod('ShareXmlToCustomTrigger',$N); $toS=$FT.GetMethod('ShareXmlToSpell',$N)
function Read-Line($l){ $m=$chat.Match("(1798027600)[Wed Dec 23 12:06:40 2026] \aPC 5 Bob:Bob\/a says to the group, ""$l"""); if(!$m.Success){ return $null }
 $d=New-Object 'System.Collections.Generic.Dictionary[string,string]'; $x=[xml]$m.Groups['xml'].Value; foreach($k in $x.DocumentElement.Attributes){ $d[$k.Name]=$k.Value }; return ,$d }
function Call($m,$d){ $x=[object[]]::new(1); $x[0]=$d.PSObject.BaseObject; $m.Invoke($f,$x) }
$rows=[IO.File]::ReadAllLines($tsv,[Text.Encoding]::UTF8)|%{,$_.Split("`t")}; $re=New-Object System.Collections.ArrayList; $bad=0; $timers=0; $odd=New-Object System.Collections.ArrayList
foreach($r in $rows){ try{ $t=(Call $toT (Read-Line $r[0])); [void]$re.Add($t.RegEx); if($t.SoundType -ne 3 -or !$t.SoundData){ [void]$odd.Add("trigger: "+$r[0]) }
  }catch{ $bad++; [void]$re.Add($null); [void]$odd.Add($_.Exception.GetBaseException().Message+' '+$r[0]) }
 try{ if($r[1]){ $s=(Call $toS (Read-Line $r[1])); if($s.TimerValue -gt 0 -and $s.Name -eq $t.TimerName){ $timers++ }else{ [void]$odd.Add("timer: "+$r[1]+" -> "+$s.Name+" / "+$t.TimerName) } } }catch{ [void]$odd.Add('timer '+$_.Exception.GetBaseException().ToString().Substring(0,300)) } }
$own=0; $extra=0; $wide=New-Object System.Collections.ArrayList
for($i=0;$i -lt $rows.Count;$i++){ if(!$re[$i]){continue}; $o=[regex]::new($re[$i].ToString()); if($o.IsMatch($rows[$i][2])){$own++}; $n=0; for($j=0;$j -lt $rows.Count;$j++){ if($j -ne $i -and $o.IsMatch($rows[$j][2])){$n++} }; if($n){ $extra++; [void]$wide.Add("$n others: $o") } }
@("$($rows.Count) lines; ACT read $($rows.Count-$bad); its pattern hears its own line: $own; $timers timers fit their trigger; $extra patterns also hear another one's line")+@($odd|select -First 6)+@($wide|select -First 14)+@($(if($own -eq $rows.Count -and $rows.Count){"PASS"}else{"FAIL"}))|Set-Content $out -Encoding UTF8
