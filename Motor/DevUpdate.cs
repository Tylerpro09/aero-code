using System;
using System.IO;
using System.IO.Compression;
using System.Collections.Generic;
using System.Diagnostics;
using System.Net;
using System.Security.Cryptography;
using System.Text;
using System.Text.RegularExpressions;
using System.Web.Script.Serialization;
using System.Windows.Forms;

class DevUpdate {
 public class Asset {public long size{get;set;} public string sha256{get;set;} public string signature{get;set;} public string url{get;set;}}
 public class Feed {
  public int schema{get;set;} public string channel{get;set;} public string arch{get;set;}
  public string version{get;set;} public string build{get;set;} public int profile{get;set;}
  public int minBuild{get;set;} public Dictionary<string,Asset> files{get;set;}
 }
 const string endpoint="https://raw.githubusercontent.com/Tylerpro09/Aero-Updates/main/channels/dev.json";
 static string home=AppDomain.CurrentDomain.BaseDirectory;
 static string current=FileVersionInfo.GetVersionInfo(Path.Combine(home,"Aero.exe")).FileVersion;
 static void Check(bool ok){if(!ok)throw new InvalidDataException("Paquete o firma de Aero Dev incorrectos.");}
 static void Verify(byte[] data,string sig){
  using(var key=new RSACryptoServiceProvider(new CspParameters(24){Flags=CspProviderFlags.CreateEphemeralKey}))
  using(var reader=new StreamReader(typeof(DevUpdate).Assembly.GetManifestResourceStream("key"))){
   key.FromXmlString(reader.ReadToEnd());
   Check(key.VerifyData(data,"SHA256",Convert.FromBase64String(sig)));
  }
 }
 static byte[] Download(string url,long max){
  var r=(HttpWebRequest)WebRequest.Create(url);
  r.Timeout=20000;r.ReadWriteTimeout=30000;r.UserAgent="AeroDev/"+current;
  using(var response=r.GetResponse())
  using(var input=response.GetResponseStream())
  using(var dest=new MemoryStream()){
   byte[] buf=new byte[65536];int n;
   while((n=input.Read(buf,0,buf.Length))>0){Check(dest.Length+n<=max);dest.Write(buf,0,n);}
   return dest.ToArray();
  }
 }
 static Feed Read(byte[] data,string sig){
  Verify(data,sig);
  var m=new JavaScriptSerializer().Deserialize<Feed>(Encoding.UTF8.GetString(data));
  Check(m.schema==1 && m.channel=="dev" && m.arch=="windows-x64" && m.profile==1 &&
    m.minBuild>=10240 && Environment.OSVersion.Version.Build>=m.minBuild &&
    Regex.IsMatch(m.version,@"^\d+\.\d+\.\d+\+dev\.[a-zA-Z0-9.-]+$") && m.build=="v"+m.version);
  foreach(string file in new[]{"Aero.exe","AeroMotor.exe","AeroUpdater.exe","Aero-Portable.zip","Setup.exe"}){
   var a=m.files[file];
   Check(a.size>0 && a.size<=134217728 && a.url=="https://github.com/Tylerpro09/Aero-Updates/releases/download/"+Uri.EscapeDataString(m.build)+"/"+file);
  }
  return m;
 }
 static void Validate(Asset a,byte[] b){
  using(var h=SHA256.Create()) Check(b.Length==a.size && BitConverter.ToString(h.ComputeHash(b)).Replace("-","").ToLowerInvariant()==a.sha256);
  Verify(b,a.signature);
 }
 // El cliente anterior solo copia el selector y el actualizador.
 static void Health(){
  string folder=Path.Combine(home,"AeroUpdate","channels");
  var m=Read(File.ReadAllBytes(Path.Combine(folder,"manifest")),File.ReadAllText(Path.Combine(folder,"signature")));
  string version=m.version.Split('+')[0];Check(current==version+".0");
  foreach(string f in new[]{"Aero.exe","AeroUpdater.exe"})Validate(m.files[f],File.ReadAllBytes(Path.Combine(home,f)));
  var zip=File.ReadAllBytes(Path.Combine(folder,"package.zip"));Validate(m.files["Aero-Portable.zip"],zip);
  const string name="AeroMotor.exe";string target=Path.Combine(home,name);
  if(File.Exists(target))Validate(m.files[name],File.ReadAllBytes(target));
  else using(var archive=new ZipArchive(new MemoryStream(zip))){
   var entry=archive.GetEntry(name);Check(entry.Length==m.files[name].size);
   using(var buffer=new MemoryStream()){
    using(var stream=entry.Open())stream.CopyTo(buffer);
    Validate(m.files[name],buffer.ToArray());
    string tmp=target+"."+Guid.NewGuid().ToString("N");
    try{File.WriteAllBytes(tmp,buffer.ToArray());File.Move(tmp,target);}finally{File.Delete(tmp);}
   }
  }
  File.WriteAllText(Path.Combine(home,"AeroUpdate","pending","health.ok"),version);
 }
 [STAThread] static int Main(string[] args){
  var mode=args.Length==0?"--manual":args[0];
  try{
   if(mode=="--aero-health"){Health();return 0;}
   ServicePointManager.SecurityProtocol=SecurityProtocolType.Tls12;
   var m=Read(Download(endpoint,262144),Encoding.ASCII.GetString(Download(endpoint+".sig",4096)));
   if(mode=="--verify-remote"){
    foreach(var a in m.files.Values)Validate(a,Download(a.url,a.size));
    Check(m.version.Split('+')[0]+".0"==current);return 0;
   }
   if(new Version(m.version.Split('+')[0]+".0")<=new Version(current)){
    if(mode=="--manual")MessageBox.Show("Aero Dev está actualizado ("+current+").","Aero Dev");return 0;
   }
   bool setup=File.Exists(Path.Combine(home,"unins000.exe"));
   string file=setup?"Setup.exe":"Aero-Portable.zip";
   if(MessageBox.Show("¿Descargar Aero Dev "+m.version+"? Cierra Aero antes de instalar la actualización.","Aero Dev",MessageBoxButtons.YesNo)!=DialogResult.Yes)return 0;
   var asset=m.files[file];var data=Download(asset.url,asset.size);Validate(asset,data);
   using(var save=new SaveFileDialog{FileName="AeroDev-"+m.version+"-"+file,Filter=setup?"Instalador|*.exe":"Portable|*.zip"}){
    if(save.ShowDialog()==DialogResult.OK){File.WriteAllBytes(save.FileName,data);MessageBox.Show("Descarga verificada. "+(setup?"Ejecuta el instalador para actualizar.":"Extrae el ZIP en una carpeta nueva."),"Aero Dev");}
   }
   return 0;
  }catch(Exception e){if(mode=="--manual")MessageBox.Show(e.Message,"Error al actualizar Aero Dev");return 1;}
 }
}
