using System;
using System.IO;
using System.IO.Compression;
using System.Collections.Generic;
using System.Net;
using System.Text;
using System.Text.RegularExpressions;
using System.Security.Cryptography;
using System.Diagnostics;
using System.Threading;
using System.Web.Script.Serialization;
using System.Windows.Forms;
using System.Reflection;
[assembly: AssemblyProduct("Aero")]
[assembly: AssemblyInformationalVersion("0.2.0")]
[assembly: AssemblyVersion("0.2.0")]
public class Artifact {public string sha256,signature,url; public long size;}
public class Manifest {public string version,arch,channel,build,published,notes;public int? profile;public bool channelUI;public int schema,minBuild;public Dictionary<string,Artifact> files;}
class AeroUpdater {
 const string Repo="Tylerpro09/Aero-Updates";
 const string Raw="https://raw.githubusercontent.com/"+Repo+"/main/";
 const string Api="https://api.github.com/repos/"+Repo+"/releases";
 const string Releases="https://github.com/"+Repo+"/releases";
 const string None="No hay versiones publicadas disponibles.";
 static readonly string[] Names={"Aero.exe","AeroUpdater.exe","Setup.exe","Aero-Portable.zip"};
 static string root,cache,current;
 static bool portable;
 static JavaScriptSerializer json=new JavaScriptSerializer();
 static string Hash(byte[] bytes){using(var h=SHA256.Create())return BitConverter.ToString(h.ComputeHash(bytes)).Replace("-","").ToLowerInvariant();}
 static string Text(byte[] b){return Encoding.UTF8.GetString(b);}
 static void Require(bool ok,string why){if(!ok)throw new InvalidDataException(why);}
 static void Verify(byte[] b,string sig){
 using(var rsa=new RSACryptoServiceProvider(new CspParameters(24){Flags=CspProviderFlags.CreateEphemeralKey})){
 using(var r=new StreamReader(Assembly.GetExecutingAssembly().GetManifestResourceStream("key")))rsa.FromXmlString(r.ReadToEnd());
 Require(rsa.VerifyData(b,"SHA256",Convert.FromBase64String(sig.Trim())),"Firma inválida");
 }}
 static Version Stable(string s){
 Require(s!=null && Regex.IsMatch(s,@"\A(0|[1-9][0-9]*)\.(0|[1-9][0-9]*)\.(0|[1-9][0-9]*)\z"),"SemVer estable inválida");
 return Version.Parse(s);}
 static void Atomic(string path,byte[] bytes){
 string tmp=path+".tmp"; File.WriteAllBytes(tmp,bytes);if(File.Exists(path))File.Replace(tmp,path,null);else File.Move(tmp,path);}
 static byte[] Get(string url,string key,int limit){
 string path=Path.Combine(cache,key), et=path+".etag";
 var req=(HttpWebRequest)WebRequest.Create(url); req.UserAgent="Aero/"+current;req.Timeout=20000;req.ReadWriteTimeout=30000;req.AutomaticDecompression=DecompressionMethods.GZip|DecompressionMethods.Deflate;
 if(File.Exists(path)&&File.Exists(et))req.Headers[HttpRequestHeader.IfNoneMatch]=File.ReadAllText(et);
 try{using(var res=(HttpWebResponse)req.GetResponse()){
 Require(res.ResponseUri.Scheme=="https","Transporte inválido");
 using(var stream=res.GetResponseStream())using(var ms=new MemoryStream()){
 byte[] buf=new byte[65536];int n;
 while((n=stream.Read(buf,0,buf.Length))>0){Require(ms.Length+n<=limit,"Exceso de tamaño");ms.Write(buf,0,n);}
 var bytes=ms.ToArray();File.Delete(et);Atomic(path,bytes);
 if(!String.IsNullOrEmpty(res.Headers["ETag"]))File.WriteAllText(et,res.Headers["ETag"]);return bytes;}}}
 catch(WebException e){using(var res=e.Response as HttpWebResponse){if(res!=null&&res.StatusCode==HttpStatusCode.NotModified&&File.Exists(path)&&new FileInfo(path).Length<=limit){Log("304 "+key);return File.ReadAllBytes(path);}throw;}}
 }
 static void Log(string s){try{File.AppendAllText(Path.Combine(cache,"status.log"),DateTime.UtcNow.ToString("s")+" "+s+Environment.NewLine);}catch{}}
 static Manifest Parse(byte[] body,string sig){
 Verify(body,sig);var m=json.Deserialize<Manifest>(Text(body));
 Require(m.schema==1&&m.channel=="stable"&&m.arch=="windows-x64"&&Environment.Is64BitOperatingSystem,"Arquitectura incompatible");
 if(m.version==null)return m;
 Stable(m.version);Require(Environment.OSVersion.Version.Build>=m.minBuild,"Windows incompatible");
 foreach(var k in Names)Require(m.files.ContainsKey(k)&&m.files[k].size>0&&m.files[k].size<=134217728,"Paquete incompleto");
 return m;}
 static void CheckFile(Manifest m,string name,byte[] b){
 var a=m.files[name];Require(a.size==b.Length&&a.sha256==Hash(b),"SHA-256 o tamaño inválido: "+name);Verify(b,a.signature);}

 class State {
  public string installedDate="";
  public string installed="stable",selected="stable",version=current,build="",checkedAt="",message="Sin comprobar",phase="idle",target="",notes="",published="",pending="",recovery="",digest="",channelChecked="",lastSuccess="";
  public bool legacy,down;
  public long total,received;
  public double speed;
  public int successes,failures,switches;
  public long duration,day;
 }
 class Prefs { public bool auto=true,background=true,restart=true,notify=true,metered=false,share=false; }
 static State s;
 static Prefs pref;
 static string PathIn(string name){return Path.Combine(cache,name);}
 static T Read<T>(string name) where T:new(){
  var path=PathIn(name);
  return File.Exists(path)?json.Deserialize<T>(File.ReadAllText(path)):new T();
 }
 static void Save(string phase,string message){
  s.phase=phase;s.message=message;
  Atomic(PathIn("state.json"),Encoding.UTF8.GetBytes(json.Serialize(s)));
 }
 static void Day(){
  long day=(long)(DateTime.UtcNow-new DateTime(1970,1,1)).TotalDays;
  if(s.day!=day){s.day=day;s.duration=0;s.successes=s.failures=s.switches=0;}
 }
 static void Record(string result){
  File.AppendAllText(PathIn("history.jsonl"),json.Serialize(new {at=DateTime.UtcNow,channel=s.selected,version=s.target,result=result,duration=s.duration})+Environment.NewLine);
 }
 static void Channel(string value){Require(value!=null&&Regex.IsMatch(value,@"\A(stable|beta|dev|canary)\z"),"Canal inválido");}
 static Version Core(string value){return Stable(value.Split('+')[0]);}
 static Manifest Validate(byte[] bytes,string signature,string channel){
  Channel(channel);
  Verify(bytes,signature);
  var m=json.Deserialize<Manifest>(Text(bytes));
  Require(m!=null&&m.channel==channel&&m.schema==1,"El manifiesto pertenece a otro canal");
  if(m.version==null){Require(m.files!=null&&m.files.Count==0,"Manifiesto incompleto");return m;}
  Require(m.arch=="windows-x64"&&Environment.Is64BitOperatingSystem&&m.minBuild>=10240&&Environment.OSVersion.Version.Build>=m.minBuild,"Windows o arquitectura incompatible");
  Require(m.profile==1,"Perfil incompatible. Conserva el canal actual o utiliza un perfil independiente.");
  Require(m.build=="v"+m.version&&Regex.IsMatch(m.version,@"^\d+\.\d+\.\d+(\+[A-Za-z0-9.-]+)?$")&&!String.IsNullOrEmpty(m.notes),"Compilación incompatible");
  Core(m.version);
  DateTimeOffset.Parse(m.published);
  Require(channel=="stable" ? !m.version.Contains("+") : m.version.Contains("+"+channel+"."),"Versión de otro canal");
  foreach(string n in Names){
   var a=m.files[n];
   Require(a.size>0&&a.size<=134217728&&a.url==Releases+"/download/"+Uri.EscapeDataString(m.build)+"/"+n&&a.sha256.Length==64&&!String.IsNullOrEmpty(a.signature),"Paquete inválido");
  }
  return m;
 }
 [System.Runtime.InteropServices.ComImport,System.Runtime.InteropServices.Guid("DCB00008-570F-4A9B-8D69-199FDBA5723B"),System.Runtime.InteropServices.InterfaceType(System.Runtime.InteropServices.ComInterfaceType.InterfaceIsIUnknown)]
 interface Cost {void GetCost(out uint value,IntPtr destination);}
 static bool Limited(){
  if(pref.metered)return false;
  try{
   var manager=(Cost)Activator.CreateInstance(Type.GetTypeFromCLSID(new Guid("DCB00C01-570F-4A9B-8D69-199FDBA5723B")));
   uint value;manager.GetCost(out value,IntPtr.Zero);
   return value!=1;
  }catch{return true;}
 }
 static void Cancelled(){if(File.Exists(PathIn("cancel")))throw new OperationCanceledException();}
 static void Download(Manifest m,byte[] manifest,string signature){
  string file=Names[3];
  var a=m.files[file];s.total=a.size;s.received=0;s.speed=0;
  Save("download","Descargando actualización");
  var req=(HttpWebRequest)WebRequest.Create(a.url);req.UserAgent="Aero/"+current;req.Timeout=30000;req.ReadWriteTimeout=30000;
  using(var res=(HttpWebResponse)req.GetResponse()){
   Require(res.ResponseUri.Scheme=="https","Se requiere HTTPS");
   using(var input=res.GetResponseStream())using(var ms=new MemoryStream()){
    var watch=Stopwatch.StartNew();long previous=0;
    var buf=new byte[32768];int n;
    while((n=input.Read(buf,0,buf.Length))>0){
     Cancelled();Require(ms.Length+n<=a.size,"Tamaño incorrecto");
     ms.Write(buf,0,n);s.received=ms.Length;
     if(watch.ElapsedMilliseconds-previous>200 || s.received==a.size){
      previous=watch.ElapsedMilliseconds;s.speed=ms.Length/Math.Max(.001,watch.Elapsed.TotalSeconds);
      Save("download","Descargando actualización");
     }
    }
    Cancelled();var bytes=ms.ToArray();
    Save("verify","Verificando integridad");
    Require(bytes.Length==a.size&&Hash(bytes)==a.sha256,"Archivo incompleto o dañado");
    Save("verify","Verificando firma digital");Verify(bytes,a.signature);
    Save("prepare","Preparando instalación");
    Extract(m,bytes);
    Atomic(PathIn("package.zip"),bytes);
   }
  }
  Atomic(PathIn("manifest"),manifest);Atomic(PathIn("signature"),Encoding.UTF8.GetBytes(signature));
  s.pending=m.channel;s.selected=m.channel;
  Save("ready",s.pending==s.installed?"Reinicio necesario":"Cambio de canal pendiente");
 }
 static Dictionary<string,byte[]> Extract(Manifest m,byte[] bytes){
  CheckFile(m,Names[3],bytes);
  var result=new Dictionary<string,byte[]>();
  using(var zip=new ZipArchive(new MemoryStream(bytes),ZipArchiveMode.Read)){
   foreach(string name in new[]{Names[0],Names[1]}){
    var e=zip.GetEntry(name);Require(e!=null&&e.Length==m.files[name].size,"ZIP inválido");
    using(var stream=e.Open())using(var ms=new MemoryStream()){
     stream.CopyTo(ms);var data=ms.ToArray();CheckFile(m,name,data);result[name]=data;
    }
   }
  }
  return result;
 }
 static void Check(string mode,string channel,string expected){
  bool automatic=mode=="auto";
  if(automatic && (!pref.auto || s.pending!=""))return;
  if(automatic && File.Exists(PathIn("last"))&&DateTime.UtcNow-File.GetLastWriteTimeUtc(PathIn("last"))<TimeSpan.FromHours(6))return;
  Channel(channel);
  if(s.pending!="")return;
  s.selected=channel;s.target="";s.notes="";s.published="";s.legacy=false;s.down=false;s.received=s.total=0;
  if(Limited()){Save("limited","Red de uso medido o desconocida. Autoriza el uso de esta conexión para continuar.");return;}
  File.Delete(PathIn("cancel"));
  Save("checking","Buscando actualizaciones");
  var prefix=Raw+"channels/"+channel+".json";
  var bytes=Get(prefix,channel+".json",65536);
  var signature=Text(Get(prefix+".sig",channel+".sig",2048));
  Save("verify","Verificando firma digital");
  var m=Validate(bytes,signature,channel);
  s.checkedAt=DateTime.UtcNow.ToString("o");s.channelChecked=channel;
  if(channel==s.installed)File.WriteAllText(PathIn("last"),current);
  if(m.version==null){Save("empty","Canal sin versiones publicadas");return;}
  s.digest=Hash(bytes);s.target=m.version;s.notes=m.notes;s.published=m.published;s.legacy=!m.channelUI;s.total=m.files[Names[3]].size;
  s.down=Core(m.version)<Core(s.version)||(s.installed!=channel&&Core(m.version)==Core(s.version)&&(!m.channelUI||s.version.Contains("+")));
  if(channel==s.installed && (Core(m.version)<Core(s.version) || (Core(m.version)==Core(s.version)&&(s.build==m.build||!m.channelUI||s.build==""||(s.installedDate!=""&&DateTimeOffset.Parse(m.published)<=DateTimeOffset.Parse(s.installedDate)))))){
   Save("current","Aero está actualizado");return;
  }
  Save("available","Nueva versión disponible");
  if(mode=="install"){
   Require(expected==Hash(bytes),"La publicación cambió. Vuelve a comprobarla.");
   Download(m,bytes,signature);
  }else if(automatic && pref.background && m.channelUI && !s.down)Download(m,bytes,signature);
  if(automatic && pref.notify){
   using(var tray=new NotifyIcon()){tray.Icon=System.Drawing.SystemIcons.Information;tray.Visible=true;tray.ShowBalloonTip(5000,"Aero",s.message+" · "+s.target,ToolTipIcon.Info);Thread.Sleep(5500);}
  }
 }

 static void Snapshot(string from,string to){
  if(!Directory.Exists(from))return;
  Require((File.GetAttributes(from)&FileAttributes.ReparsePoint)==0,"Perfil con vínculos: se requiere copia manual");
  Directory.CreateDirectory(to);
  foreach(string f in Directory.GetFiles(from)){
   Require((File.GetAttributes(f)&FileAttributes.ReparsePoint)==0,"Archivo vinculado en el perfil");
   File.Copy(f,Path.Combine(to,Path.GetFileName(f)),false);
  }
  foreach(string d in Directory.GetDirectories(from))Snapshot(d,Path.Combine(to,Path.GetFileName(d)));
 }
 static void Restore(){
  Save("rollback","Restaurando versión anterior");
  foreach(var n in new[]{Names[0],Names[1]}){
   var f=Path.Combine(s.recovery,n);
   if(File.Exists(f))Atomic(Path.Combine(root,n),File.ReadAllBytes(f));
  }
  File.Delete(PathIn("transaction"));s.pending="";s.selected=s.installed;
  Save("failed","Se restauró la versión anterior");
 }
 static void Apply(int pid,bool restart){
  if(s.pending==""||(!pref.restart&&!restart))return;
  if(pid>0){try{using(var p=Process.GetProcessById(pid))Require(p.WaitForExit(120000),"Cierra Aero para actualizar");}catch(ArgumentException){}}
  var watch=Stopwatch.StartNew();
  var m=Validate(File.ReadAllBytes(PathIn("manifest")),File.ReadAllText(PathIn("signature")),s.pending);
  Require(m.version==s.target && s.digest==Hash(File.ReadAllBytes(PathIn("manifest"))),"Cambio de versión inesperado");
  var apps=Extract(m,File.ReadAllBytes(PathIn("package.zip")));
  foreach(var process in Process.GetProcessesByName("Aero")){
   using(process){
    string exe=null;
    try{exe=process.MainModule.FileName;}catch{}
    Require(!String.Equals(exe,Path.Combine(root,Names[0]),StringComparison.OrdinalIgnoreCase),"Cierra las demás ventanas de Aero");
   }
  }
  Save("prepare","Creando punto de recuperación");
  string backup=PathIn("recovery-"+DateTime.UtcNow.Ticks);Directory.CreateDirectory(backup);
  foreach(var name in apps.Keys){
   var file=Path.Combine(root,name);
   if(File.Exists(file))File.Copy(file,Path.Combine(backup,name));
  }
  {
   string profile=portable?Path.Combine(root,"Data"):Path.Combine(Environment.GetFolderPath(Environment.SpecialFolder.LocalApplicationData),"AeroData");
   Snapshot(profile,Path.Combine(backup,"Profile"));
  }
  s.recovery=backup;
  Save("install","Instalando actualización");
  Atomic(PathIn("transaction"),Encoding.UTF8.GetBytes(backup));
  try{
   foreach(var a in apps)Atomic(Path.Combine(root,a.Key),a.Value);
   var ok=Path.Combine(root,"AeroUpdate","pending","health.ok");Directory.CreateDirectory(Path.GetDirectoryName(ok));File.Delete(ok);
   using(var p=Process.Start(new ProcessStartInfo(Path.Combine(root,Names[0]),"--aero-health"){WorkingDirectory=root,UseShellExecute=false})){
    if(!p.WaitForExit(30000)){p.Kill();p.WaitForExit();throw new Exception("Inicio agotado");}
    Require(p.ExitCode==0&&File.Exists(ok)&&File.ReadAllText(ok)==m.version.Split('+')[0],"Inicio fallido");
   }
   foreach(var name in apps.Keys)CheckFile(m,name,File.ReadAllBytes(Path.Combine(root,name)));
   File.Delete(ok);
  }catch{Restore();throw;}
  if(s.installed!=m.channel)s.switches++;
  s.successes++;s.duration=watch.ElapsedMilliseconds;
  s.installedDate=m.published;s.installed=s.selected=m.channel;s.version=m.version;s.build=m.build;s.pending="";
  s.lastSuccess=DateTime.UtcNow.ToString("o");
  Save("current","Instalación verificada · "+m.channel);
  File.Delete(PathIn("transaction"));File.Delete(PathIn("package.zip"));File.Delete(PathIn("last"));Record("ok");
  if(restart)Process.Start(new ProcessStartInfo(Path.Combine(root,Names[0])){WorkingDirectory=root,UseShellExecute=false});
 }
 [STAThread] static int Main(string[] args){
  if(args.Length<2)return 2;
  ServicePointManager.SecurityProtocol=SecurityProtocolType.Tls12;
  Uri proxy;if(Uri.TryCreate(Environment.GetEnvironmentVariable("HTTPS_PROXY"),UriKind.Absolute,out proxy))WebRequest.DefaultWebProxy=new WebProxy(proxy);
  current=Assembly.GetExecutingAssembly().GetName().Version.ToString(3);
  root=Path.GetFullPath(args[1]);portable=File.Exists(Path.Combine(root,"portable.flag"));
  cache=Path.Combine(root,"AeroUpdate","channels");Directory.CreateDirectory(cache);
  string mode=args[0];
  using(var gate=new Mutex(false,@"Local\AeroChannels-"+Hash(Encoding.UTF8.GetBytes(root.ToUpperInvariant())))){
   try{if(!gate.WaitOne(mode=="auto"?0:90000))return 3;}catch(AbandonedMutexException){}
   try{
    if(mode=="verify"){
     var manifest=Parse(File.ReadAllBytes(Path.Combine(root,"update.json")),File.ReadAllText(Path.Combine(root,"update.json.sig")));
     if(manifest.version!=null)foreach(var n in Names)CheckFile(manifest,n,File.ReadAllBytes(Path.Combine(root,n)));
     return 0;
    }
    s=Read<State>("state.json");pref=Read<Prefs>("prefs.json");
    Channel(s.installed);Channel(s.selected);Day();
    if(args.Length>=7 && !File.Exists(PathIn("transaction"))){
     Channel(args[5]);Require(Core(args[6])==Core(current),"Versión de origen inválida");
     if(s.version!=args[6]||s.installed!=args[5]||s.build==""){
      s.installedDate="";s.installed=s.selected=args[5];s.version=args[6];s.build="v"+s.version;
      s.pending=s.target=s.notes=s.checkedAt="";File.Delete(PathIn("last"));
      Save("idle","Sin comprobar");
     }
    }
    if(mode=="auto" && !File.Exists(PathIn("transaction")) && (s.phase=="checking"||s.phase=="download"||s.phase=="verify"||s.phase=="prepare"||s.phase=="install")){
     Save(s.pending==""?"idle":"ready","Operación interrumpida. Puedes volver a intentarlo.");
    }
    if(File.Exists(PathIn("transaction"))){
     if(s.phase=="current"&&s.pending=="")File.Delete(PathIn("transaction"));
     else {Restore();return 1;}
    }

    if(mode=="pref"){
     var field=typeof(Prefs).GetField(args[3]);
     Require(field!=null&&field.FieldType==typeof(bool),"Preferencia inválida");
     field.SetValue(pref,!((bool)field.GetValue(pref)));
     Atomic(PathIn("prefs.json"),Encoding.UTF8.GetBytes(json.Serialize(pref)));return 0;
    }
    if(mode=="discard"){
     File.Delete(PathIn("package.zip"));s.pending="";s.selected=s.installed;s.target="";s.notes="";
     Save("idle","Cambio cancelado");return 0;
    }
    if(mode=="apply"||mode=="restart"){Apply(int.Parse(args[2]),mode=="restart");return 0;}
    if(mode=="auto"||mode=="manual"||mode=="install"){
     if(mode=="install")Require(s.phase=="available"&&args.Length>=5&&args[3]==s.selected&&args[4]==s.digest,"Confirma la versión disponible");
     Check(mode,mode=="auto"?s.installed:args[3],args.Length>4?args[4]:"");return 0;
    }
    return 2;
   }catch(Exception e){
    Log(e.ToString());
    if(s!=null){
     if(e is OperationCanceledException){Save("idle","Descarga cancelada");return 0;}
     s.failures++;
     if(s.phase!="failed")Save(s.pending!=""?"ready":"failed",e is WebException?"Error de conexión":e is IOException && !(e is InvalidDataException)?"No se pudo completar la operación. Comprueba espacio y archivos en uso.":"Actualización incompatible o firma inválida");
     Record("failed");
    }
    return 1;
   }finally{gate.ReleaseMutex();}
  }
 }
}




