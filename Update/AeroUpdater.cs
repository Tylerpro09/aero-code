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
public class Artifact {public string sha256,signature; public long size;}
public class Manifest {public string version,arch,channel;public int schema,minBuild;public Dictionary<string,Artifact> files;}
class AeroUpdater {
 const string Repo="Tylerpro09/Aero-Updates";
 const string Raw="https://raw.githubusercontent.com/"+Repo+"/main/";
 const string Api="https://api.github.com/repos/"+Repo+"/releases";
 const string Releases="https://github.com/"+Repo+"/releases";
 const string None="No hay versiones publicadas disponibles.";
 static readonly string[] Names={"Aero.exe","AeroUpdater.exe","Setup.exe","Aero-Portable.zip"};
 static string root,cache,current;
 static bool manual,portable;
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
 static string Package(){return portable?Names[3]:Names[2];}
 static void Check(){
 string pending=Path.Combine(cache,"pending");
 byte[] body;
 try{body=Get(Raw+"update.json","manifest",65536);}
 catch(WebException e){if(e.Status==WebExceptionStatus.ProtocolError&&Text(Get(Api,"releases",2097152)).Trim()=="[]"){Notify(None);return;}throw;}
 var sig=Get(Raw+"update.json.sig","signature",2048);
 var m=Parse(body,Text(sig));
 if(m.version==null){Notify(None);return;}
 if(Stable(m.version)<=Stable(current)){Notify("Aero "+current+" está actualizado.");return;}
 var latest=json.Deserialize<Dictionary<string,object>>(Text(Get(Api+"/latest","latest",1048576)));
 Require((string)latest["tag_name"]=="v"+m.version,"Publicación en proceso");
 string name=Package();
 var bytes=Get(Releases+"/latest/download/"+name,name,checked((int)m.files[name].size));
 CheckFile(m,name,bytes);
 Directory.CreateDirectory(pending);
 Atomic(Path.Combine(pending,name),bytes);Atomic(Path.Combine(pending,"manifest"),body);Atomic(Path.Combine(pending,"sig"),sig);
 Atomic(Path.Combine(pending,"ready"),Encoding.UTF8.GetBytes(m.version));
 File.Delete(Path.Combine(cache,name));File.Delete(Path.Combine(cache,name+".etag"));
 string msg="Aero "+m.version+" se instalará cuando cierres el navegador.";
 Log(msg);if(manual)MessageBox.Show(msg,"Aero");else {using(var tray=new NotifyIcon()){tray.Icon=System.Drawing.SystemIcons.Information;tray.Visible=true;tray.ShowBalloonTip(6000,"Aero",msg,ToolTipIcon.Info);Thread.Sleep(6500);}}
 }
 static void Notify(string s){Log(s);if(manual)MessageBox.Show(s,"Actualizaciones de Aero");}
 static void Wait(int pid){try{using(var p=Process.GetProcessById(pid))Require(p.WaitForExit(120000),"Aero sigue abierto");}catch(ArgumentException){}}
 static void Clean(string dir){foreach(var n in new[]{"ready","sig","manifest","Setup.exe","Aero-Portable.zip","old-Aero.exe","old-AeroUpdater.exe","health.ok"})File.Delete(Path.Combine(dir,n));}

 static void Apply(int pid){
 Wait(pid);
 string dir=Path.Combine(cache,"pending");
 if(!File.Exists(Path.Combine(dir,"ready")))return;
 var m=Parse(File.ReadAllBytes(Path.Combine(dir,"manifest")),File.ReadAllText(Path.Combine(dir,"sig")));
 if(Stable(m.version)<=Stable(current)){Clean(dir);return;}
 var pkg=Path.Combine(dir,Package());var bytes=File.ReadAllBytes(pkg);CheckFile(m,Package(),bytes);
 var apps=new[]{Names[0],Names[1]};
 foreach(var a in apps)if(File.Exists(Path.Combine(root,a)))File.Copy(Path.Combine(root,a),Path.Combine(dir,"old-"+a),true);
 try{
 if(portable){
 using(var zip=new ZipArchive(new MemoryStream(bytes),ZipArchiveMode.Read)){
 foreach(var a in apps){var e=zip.GetEntry(a);Require(e!=null&&e.Length==m.files[a].size,"ZIP inválido");
 using(var input=e.Open())using(var ms=new MemoryStream()){input.CopyTo(ms);var data=ms.ToArray();CheckFile(m,a,data);Atomic(Path.Combine(root,a),data);}}}
 }else{
 using(var p=Process.Start(new ProcessStartInfo(pkg,"/VERYSILENT /SUPPRESSMSGBOXES /NORESTART /SP- /DIR=\""+root+"\""){UseShellExecute=false,WorkingDirectory=dir})){
 p.WaitForExit();Require(p.ExitCode==0,"Instalador fallido");}}
 foreach(var a in apps)CheckFile(m,a,File.ReadAllBytes(Path.Combine(root,a)));
 var ok=Path.Combine(dir,"health.ok");File.Delete(ok);
 using(var p=Process.Start(new ProcessStartInfo(Path.Combine(root,Names[0]),"--aero-health"){WorkingDirectory=root,UseShellExecute=false})){
 if(!p.WaitForExit(30000)){p.Kill();p.WaitForExit();throw new Exception("Tiempo de inicio agotado");}
 Require(p.ExitCode==0&&File.Exists(ok)&&File.ReadAllText(ok)==m.version,"Inicio fallido");}
 Log("Instalación verificada "+m.version);
 }catch{foreach(var a in apps){var old=Path.Combine(dir,"old-"+a);if(File.Exists(old))File.Copy(old,Path.Combine(root,a),true);}File.Delete(Path.Combine(dir,"ready"));throw;}
 Clean(dir);
 }
 [STAThread] static int Main(string[] args){
 try{
 ServicePointManager.SecurityProtocol=SecurityProtocolType.Tls12;
 current=Assembly.GetExecutingAssembly().GetName().Version.ToString(3);
 if(args.Length<2)return 2;
 root=Path.GetFullPath(args[1]);portable=File.Exists(Path.Combine(root,"portable.flag"));
 cache=Path.Combine(root,"AeroUpdate");Directory.CreateDirectory(cache);
 manual=args[0]=="manual";
 using(var gate=new Mutex(false,@"Local\AeroUpdate-"+Hash(Encoding.UTF8.GetBytes(root.ToUpperInvariant())))){
 try{if(!gate.WaitOne(args[0]=="apply"?90000:0)){if(manual)MessageBox.Show("Ya se está comprobando.","Aero");return 0;}}catch(AbandonedMutexException){}
 try{
 if(args[0]=="verify"){
 var m=Parse(File.ReadAllBytes(Path.Combine(root,"update.json")),File.ReadAllText(Path.Combine(root,"update.json.sig")));
 if(m.version!=null)foreach(var n in Names)CheckFile(m,n,File.ReadAllBytes(Path.Combine(root,n)));
 Log("Firma válida");return 0;}
 if(args[0]=="apply"){Apply(int.Parse(args[2]));return 0;}
 var last=Path.Combine(cache,"last");
 if(args[0]=="auto"&&File.Exists(last)&&DateTime.UtcNow-File.GetLastWriteTimeUtc(last)<TimeSpan.FromHours(6))return 0;
 Check();File.WriteAllText(last,current);return 0;
 }finally{gate.ReleaseMutex();}}
 }catch(Exception e){Log(e.Message);if(manual)MessageBox.Show("No se pudo verificar la actualización.\n"+e.Message,"Aero");return 1;}
 }
}
