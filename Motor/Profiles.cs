using System;
using System.IO;
using System.Linq;
using System.Drawing;
using System.Diagnostics;
using System.Collections.Generic;
using System.Web.Script.Serialization;
using System.Windows.Forms;
using System.Security.Cryptography;
using System.Text;
using System.Text.RegularExpressions;
using System.Net;
using System.Threading;
[assembly: System.Reflection.AssemblyVersion("0.3.3.0")]
[assembly: System.Reflection.AssemblyProduct("Aero Dev")]
class Profile {
 public string id,dir,name,color,engine,theme,avatar,account;
 public Profile(){}
 public Profile(string d,string n){dir=d;name=n;id=Guid.NewGuid().ToString("N");color="#16665C";engine="DuckDuckGo";theme="Sistema";}
}
class State{ public int schema=1; public bool picker=true; public int next=1;public string preferred,last;public List<Profile> profiles=new List<Profile>();}
class Snapshot{public int schema=1;public string channel;public Profile profile;public string[] history,favorites;}
partial class Picker:Form{
 static readonly JavaScriptSerializer json=new JavaScriptSerializer{MaxJsonLength=24000000};
 static string root,channel="Dev",local;
 static State state;
 static bool test;
 static Process testBrowser;
 static string PathIn(string parent,string name){
 var path=Path.Combine(parent,name);
 if(name!=Path.GetFileName(name)||name=="."||name==".."||name=="")throw new IOException("Ruta no válida");
 if((Directory.Exists(path)||File.Exists(path))&&(File.GetAttributes(path)&FileAttributes.ReparsePoint)!=0)throw new IOException("No se admiten enlaces de sistema");
 return path;}
 static string Dir(Profile p){if(!Regex.IsMatch(p.dir,@"\A(Default|Profile [1-9][0-9]{0,7})\z"))throw new IOException("Perfil no válido");return PathIn(root,p.dir);}
 static void Atomic(string file,byte[] b){
 var temp=file+"."+Guid.NewGuid().ToString("N")+".tmp";
 using(var f=new FileStream(temp,FileMode.CreateNew,FileAccess.Write,FileShare.None)){f.Write(b,0,b.Length);f.Flush(true);}
 if(File.Exists(file)){var backup=PathIn(root==Path.GetDirectoryName(file)?root:Path.GetDirectoryName(file),Path.GetFileName(file)+".bak");File.Replace(temp,file,backup);}else File.Move(temp,file);}
 static State Read(string file){
 var raw=File.ReadAllText(file);
 var header=json.DeserializeObject(raw) as Dictionary<string,object>;
 if(header==null||!header.ContainsKey("schema")||!(header["schema"] is int)||(int)header["schema"]!=1)
 throw new NotSupportedException("Esquema de perfiles incompatible. Se mantienen los datos originales.");
 var s=json.Deserialize<State>(raw);
 if(s==null||s.schema!=1)throw new NotSupportedException("Versión de perfiles incompatible");
 if(s.profiles.Count==0||s.profiles.Select(p=>p.dir).Distinct().Count()!=s.profiles.Count||s.profiles.Select(p=>p.id).Distinct().Count()!=s.profiles.Count||!s.profiles.Any(p=>p.id==s.preferred))throw new InvalidDataException();
 foreach(var p in s.profiles){Dir(p);if(!Regex.IsMatch(p.id,"^[a-f0-9]{32}$")||!Regex.IsMatch(p.color,"^#[a-fA-F0-9]{6}$")||String.IsNullOrWhiteSpace(p.name))throw new InvalidDataException();}
 return s;}
 static void Save(){Atomic(local,Encoding.UTF8.GetBytes(json.Serialize(state)));}
 static void LoadState(){
 Directory.CreateDirectory(root);local=PathIn(root,"Local State");
 if(!File.Exists(local)&&!File.Exists(local+".bak")){
 state=new State();var first=new Profile("Default","Personal");state.profiles.Add(first);state.preferred=first.id;Directory.CreateDirectory(Dir(first));Save();Save();return;}
 try{state=Read(local);}catch(NotSupportedException){throw;}catch{
 var backup=PathIn(root,"Local State.bak");state=Read(backup);
 if(File.Exists(local))File.Move(local,local+".invalid-"+Guid.NewGuid().ToString("N"));
 Save();}
 }
 static Profile Add(string name){
 string d;do{d="Profile "+state.next++;}while(Directory.Exists(PathIn(root,d))||state.profiles.Any(x=>x.dir==d));
 var p=new Profile(d,name);Directory.CreateDirectory(Dir(p));state.profiles.Add(p);Save();return p;}
 static FileStream Lock(Profile p){var path=Dir(p);if(!Directory.Exists(path))throw new IOException("No existe la carpeta del perfil.");return new FileStream(PathIn(path,"active.lock"),FileMode.OpenOrCreate,FileAccess.ReadWrite,FileShare.None);}
 static void Start(Profile p,string mode,string address=null){
 bool guest=mode=="guest";
 if(!guest&&mode=="normal"){
 var h=WindowFor(p);if(h!=IntPtr.Zero){Remember(p);ActivateWindow(h);return;}
 using(Lock(p)){Badge(p);}
 }
 var info=new ProcessStartInfo(Path.Combine(AppDomain.CurrentDomain.BaseDirectory,"AeroMotor.exe")){UseShellExecute=false};
 var e=info.EnvironmentVariables;e["AERO_DEV_MODE"]=mode;e["AERO_DEV_CHANNEL"]=channel;
 e["AERO_DEV_DIR"]=guest?"":p.dir;e["AERO_DEV_NAME"]=guest?"Invitado":p.name;e["AERO_DEV_SEARCH"]=guest?"DuckDuckGo":p.engine;e["AERO_DEV_THEME"]=guest?"Sistema":p.theme;e["AERO_DEV_COLOR"]=guest?"#476583":p.color;e["AERO_DEV_URL"]=address??"aero://inicio";
 if(test){
    e["LOCALAPPDATA"]=Path.GetDirectoryName(Path.GetDirectoryName(Path.GetDirectoryName(root)));
    testBrowser=Process.Start(info);
 }else Process.Start(info);
 if(mode=="normal")Remember(p);}
 static Button Btn(string t,int width,Action click){
 var b=new Button{Text=t,Width=width,Height=34,FlatStyle=FlatStyle.Flat,BackColor=Color.White,ForeColor=Color.FromArgb(22,54,66),Cursor=Cursors.Hand};
 b.FlatAppearance.BorderSize=0;b.Click+=(s,e)=>Safe(click);return b;}
 static void Safe(Action action){try{action();}catch(Exception ex){MessageBox.Show(ex.Message,"Aero · No se pudo completar la operación");}}
 static void Shortcut(Profile p){
 var f=Path.Combine(Environment.GetFolderPath(Environment.SpecialFolder.DesktopDirectory),"Aero "+channel+" - "+String.Join("_",p.name.Split(Path.GetInvalidFileNameChars()))+".lnk");
 if(File.Exists(f))throw new IOException("Ya existe ese acceso directo.");
 dynamic shell=Activator.CreateInstance(Type.GetTypeFromProgID("WScript.Shell"));dynamic link=shell.CreateShortcut(f);
 link.TargetPath=Application.ExecutablePath;link.IconLocation=Application.ExecutablePath+",0";
 link.WorkingDirectory=AppDomain.CurrentDomain.BaseDirectory;
 link.Arguments="--channel="+channel+" --profile-directory=\""+p.dir+"\"";link.Save();}
 static byte[] Protect(string text){return ProtectedData.Protect(Encoding.UTF8.GetBytes(text),null,DataProtectionScope.CurrentUser);}
 static string[] Links(Profile p,string name){
 var file=PathIn(Dir(p),name);if(!File.Exists(file))return new string[0];
 return Encoding.UTF8.GetString(ProtectedData.Unprotect(File.ReadAllBytes(file),null,DataProtectionScope.CurrentUser)).Split(new[]{'\n'},StringSplitOptions.RemoveEmptyEntries);}
 static void Import(Profile p){
 using(var f=new OpenFileDialog{Filter="Favoritos HTML|*.html;*.htm"}){
 if(f.ShowDialog()!=DialogResult.OK)return;
 if(new FileInfo(f.FileName).Length>8388608)throw new IOException("Máximo 8 MiB");
 var links=Links(p,"favorites.bin").ToList();int before=links.Count;
 foreach(Match m in Regex.Matches(File.ReadAllText(f.FileName),@"<a\b[^>]*?\bhref\s*=\s*[""']([^""']+)[""']",RegexOptions.IgnoreCase,TimeSpan.FromSeconds(2))){
 Uri u;var raw=WebUtility.HtmlDecode(m.Groups[1].Value);
 if(raw.Length<4096&&Uri.TryCreate(raw,UriKind.Absolute,out u)&&(u.Scheme=="http"||u.Scheme=="https")&&u.UserInfo==""&&!links.Contains(u.AbsoluteUri))links.Add(u.AbsoluteUri);
 if(links.Count>=2000)break;}
 using(var fileLock=new FileStream(PathIn(Dir(p),"favorites.lock"),FileMode.OpenOrCreate,FileAccess.Write,FileShare.None)){var merged=Links(p,"favorites.bin").Concat(links).Distinct().Take(2000);Atomic(PathIn(Dir(p),"favorites.bin"),Protect(String.Join("\n",merged)));}MessageBox.Show("Favoritos nuevos: "+(links.Count-before));}}
 static void Export(Profile p){
 using(var f=new SaveFileDialog{Filter="Favoritos HTML|*.html",FileName="Aero-favoritos.html"}){
 if(f.ShowDialog()!=DialogResult.OK)return;
 File.WriteAllLines(f.FileName,new[]{"<!DOCTYPE NETSCAPE-Bookmark-file-1>","<meta charset=utf-8><DL>"}.Concat(Links(p,"favorites.bin").Select(s=>"<DT><A HREF=\""+WebUtility.HtmlEncode(s)+"\">"+WebUtility.HtmlEncode(s)+"</A>")).Concat(new[]{"</DL>"}));}}
 static byte[] SnapshotBytes(Profile p){
 using(Lock(p)){
 var copy=json.Deserialize<Profile>(json.Serialize(p));copy.account=null;
 var snap=new Snapshot{channel=channel,profile=copy,history=Links(p,"history.bin"),favorites=Links(p,"favorites.bin")};
 return Protect(new JavaScriptSerializer{MaxJsonLength=24000000}.Serialize(snap));}}
 static Profile FromSnapshot(byte[] raw){
 if(raw.Length>25165824)throw new InvalidDataException();
 var txt=Encoding.UTF8.GetString(ProtectedData.Unprotect(raw,null,DataProtectionScope.CurrentUser));
 var snap=new JavaScriptSerializer{MaxJsonLength=24000000}.Deserialize<Snapshot>(txt);
 if(snap.schema!=1||snap.channel!=channel||snap.profile==null||String.IsNullOrWhiteSpace(snap.profile.name)||!Regex.IsMatch(snap.profile.color,"^#[0-9A-Fa-f]{6}$"))throw new InvalidDataException("Copia o canal incompatible");
 foreach(string url in snap.favorites.Concat(snap.history)){
 Uri v;if(url.Length>4096||url.Contains("\n")||!Uri.TryCreate(url,UriKind.Absolute,out v)||!(v.Scheme=="https"||v.Scheme=="http")||v.UserInfo!="")throw new InvalidDataException();}
 var p=Add(snap.profile.name+" (restaurado)");
 p.engine=snap.profile.engine;p.color=snap.profile.color;p.theme=snap.profile.theme;p.avatar=snap.profile.avatar;
 Atomic(PathIn(Dir(p),"favorites.bin"),Protect(String.Join("\n",snap.favorites)));
 Atomic(PathIn(Dir(p),"history.bin"),Protect(String.Join("\n",snap.history)));Save();return p;}
 void Backup(Profile p){using(var f=new SaveFileDialog{FileName="Perfil-"+DateTime.Now.ToString("yyyyMMdd-HHmmss")+".aerobak",Filter="Copia cifrada de Aero|*.aerobak"}){
 if(f.ShowDialog()==DialogResult.OK){var bytes=SnapshotBytes(p);using(var stream=new FileStream(f.FileName,FileMode.CreateNew))stream.Write(bytes,0,bytes.Length);}}}
 void Recover(){using(var f=new OpenFileDialog{Filter="Copia cifrada de Aero|*.aerobak"}){if(f.ShowDialog()==DialogResult.OK){if(new FileInfo(f.FileName).Length>25165824)throw new InvalidDataException();FromSnapshot(File.ReadAllBytes(f.FileName));RefreshCards();}}}
 static void Archive(Profile p){
 if(state.profiles.Count==1)throw new IOException("Conserva al menos un perfil.");
 using(Lock(p)){}
 var trash=PathIn(root,"Papelera");Directory.CreateDirectory(trash);var dest=PathIn(trash,p.id);
 var src=Dir(p);Directory.Move(src,dest);
 try{File.WriteAllText(PathIn(dest,"profile.json"),json.Serialize(p));state.profiles.Remove(p);if(state.preferred==p.id)state.preferred=state.profiles[0].id;Save();}
 catch{Directory.Move(dest,src);LoadState();throw;}}
 static void Restore(string id){
 var dest=PathIn(PathIn(root,"Papelera"),id);
 var p=json.Deserialize<Profile>(File.ReadAllText(PathIn(dest,"profile.json")));
 if(p.id!=id||state.profiles.Any(x=>x.id==id||x.dir==p.dir))throw new InvalidDataException();
 var src=Dir(p);Directory.Move(dest,src);state.profiles.Add(p);
 try{Save();}catch{Directory.Move(src,dest);LoadState();throw;}}

 FlowLayoutPanel cards;CheckBox show;
 readonly TextBox filter=new TextBox{Left=522,Top=36,Width=210,AccessibleName="Buscar perfiles",Anchor=AnchorStyles.Top|AnchorStyles.Right};
 void MoveProfile(Profile p,int position){
 var list=state.profiles;int old=list.IndexOf(p);
 if(old<0||position<0||position>=list.Count||old==position)return;
 list.RemoveAt(old);list.Insert(position,p);
 try{Save();}catch{list.RemoveAt(position);list.Insert(old,p);throw;}
 RefreshCards();}
 static ComboBox Choose(string[] values,string current,int y){var box=new ComboBox{Left=24,Top=y,Width=306,DropDownStyle=ComboBoxStyle.DropDownList};box.Items.AddRange(values);box.SelectedIndex=Math.Max(0,Array.IndexOf(values,current));return box;}
 void ProfileMenu(Profile p,Button b){
 var menu=new ContextMenuStrip{BackColor=Surface,ForeColor=Ink};menu.Closed+=(sender,args)=>menu.Dispose();
 Action<string,Action> add=(name,act)=>menu.Items.Add(name,null,(s,e)=>Safe(act));
 add("Editar perfil",()=>Edit(p));add("Personalizar perfil",()=>Editor(p,null,true));add("Administrar cuenta",()=>{Manage(p);RefreshCards();});add("Predeterminado",()=>{state.preferred=p.id;Save();RefreshCards();});
 if(state.profiles.IndexOf(p)>0){
 add("Mover al inicio",()=>MoveProfile(p,0));
 add("Mover antes",()=>MoveProfile(p,state.profiles.IndexOf(p)-1));}
 if(state.profiles.Last()!=p)add("Mover después",()=>MoveProfile(p,state.profiles.IndexOf(p)+1));
 add("Crear acceso directo",()=>Shortcut(p));add("Copia cifrada del perfil cerrado",()=>Backup(p));
 add("Duplicar perfil cerrado",()=>{FromSnapshot(SnapshotBytes(p));filter.Clear();RefreshCards();});
 add("Incógnito",()=>Start(p,"incognito"));
 add("Importar favoritos HTML",()=>{Import(p);});add("Exportar favoritos",()=>Export(p));
 add("Eliminar perfil",()=>{if(MessageBox.Show("¿Mover "+p.name+" y sus datos a la papelera de Aero?","Confirmar",MessageBoxButtons.YesNo)==DialogResult.Yes){Archive(p);RefreshCards();}});
 menu.Show(b,0,b.Height);}
 void LocalData(Profile p){
 using(var f=new Form{Text="Tú y Aero · "+channel,Font=new Font("Segoe UI",10),ClientSize=new Size(440,270),StartPosition=FormStartPosition.CenterScreen,FormBorderStyle=FormBorderStyle.FixedDialog,MaximizeBox=false,Icon=Icon}){
 var info=new Label{Left=20,Top=18,Width=400,Height=138,UseMnemonic=false,Text=p.name+" · Solo en este equipo\r\n\r\nAero Sync está desconectado. Las copias se cifran para este usuario de Windows y este canal. Cierra el perfil antes de crear una copia. Restaurar crea un perfil nuevo."};
 var save=Btn("Crear copia",185,()=>Backup(p));save.Location=new Point(20,160);
 var restore=Btn("Restaurar copia",185,Recover);restore.Location=new Point(225,160);
 var export=Btn("Exportar favoritos HTML",390,()=>Export(p));export.Location=new Point(20,205);
 f.Controls.AddRange(new Control[]{info,save,restore,export});f.ShowDialog();}}
 static void Tests(){
 var initialZoom=zoom;
 foreach(var scale in new[]{1f,1.5f,2f,2.5f,3f}){
    zoom=scale;
    using(var sample=new Picker()){
        sample.CreateControl();
        if(sample.cards.Controls.Count!=2||((Tile)sample.cards.Controls[1]).Person!=null||sample.cards.Bottom>sample.show.Top)
            throw new Exception("layout "+scale);
    }
 }
 zoom=initialZoom;
 var report=new List<string>();var sw=Stopwatch.StartNew();
 using(var f=new Picker()){f.Show();Application.DoEvents();foreach(var n in new[]{1,5,10,20,50}){
 while(state.profiles.Count<n)Add("Persona "+state.profiles.Count);
 var cpu=Process.GetCurrentProcess().TotalProcessorTime;var t=Stopwatch.StartNew();LoadState();f.RefreshCards();Application.DoEvents();t.Stop();
 if(n==5&&Environment.GetCommandLineArgs().Contains("--preview")){
 using(var image=new Bitmap(f.Width,f.Height)){f.DrawToBitmap(image,new Rectangle(Point.Empty,f.Size));image.Save("selector.png",System.Drawing.Imaging.ImageFormat.Png);}}
 var proc=Process.GetCurrentProcess();report.Add(String.Join(",",n,t.ElapsedMilliseconds,proc.PrivateMemorySize64,(proc.TotalProcessorTime-cpu).TotalMilliseconds.ToString("F0"),new FileInfo(local).Length));}
 var last=state.profiles.Last();f.MoveProfile(last,0);LoadState();
 if(state.profiles[0].id!=last.id)throw new Exception("orden");
 f.filter.Text="PERSONA 49";if(f.cards.Controls.Count!=2||!(f.cards.Controls[0] is Tile))throw new Exception("busqueda");
 f.filter.Clear();f.MoveProfile(state.profiles[0],49);LoadState();
 if(state.profiles.Last().id!=last.id||f.cards.Controls.Count!=51)throw new Exception("persistencia");
 f.Close();}
 
 var draft=new Profile("Default","Abril");draft.avatar=Symbol("★",Color.Teal);
 var created=CommitProfile(null,draft);
 if(Environment.GetCommandLineArgs().Contains("--window-test")){
    try{
       Start(created,"normal");
       for(int n=0;n<120&&WindowFor(created)==IntPtr.Zero;n++)Thread.Sleep(50);
       if(WindowFor(created)==IntPtr.Zero)throw new Exception("ventana de perfil");
       var first=testBrowser;Start(created,"normal");
       if(testBrowser!=first)throw new Exception("ventana duplicada");
    }finally{
       if(testBrowser!=null&&!testBrowser.HasExited){testBrowser.CloseMainWindow();if(!testBrowser.WaitForExit(5000))throw new Exception("cierre del perfil");}
    }
 }else Remember(created);
 state.picker=false;Save();LoadState();
 if(Last().id!=created.id||state.picker)throw new Exception("ultimo perfil");
 draft.name="Abril 2";CommitProfile(Last(),draft);LoadState();
 if(Last().name!="Abril 2"||Last().avatar!=draft.avatar)throw new Exception("editar");
 Archive(Last());LoadState();if(state.profiles.Any(x=>x.id==created.id))throw new Exception("eliminar");
 var pass=Guid.NewGuid().ToString();Authenticate("Local",pass,true);Authenticate("local",pass,false);
 try{Authenticate("Local",pass+"!",false);throw new Exception("contraseña");}catch(UnauthorizedAccessException){}
 var a=state.profiles[0];var b=state.profiles[1];
 var original=File.ReadAllBytes(local);
 File.WriteAllText(local,"{\"schema\":2}");
 try{LoadState();throw new Exception("schema");}catch(NotSupportedException){}
 if(File.ReadAllText(local)!="{\"schema\":2}")throw new Exception("overwrite");
 File.WriteAllBytes(local,original);
 Atomic(PathIn(Dir(a),"favorites.bin"),Protect("https://example.org/"));
 if(Links(b,"favorites.bin").Length!=0||Links(a,"favorites.bin").Length!=1)throw new Exception("aislamiento");
 using(Lock(a)){try{using(Lock(a)){}throw new Exception("bloqueo");}catch(IOException){}}
 Archive(b);Restore(b.id);var restored=FromSnapshot(SnapshotBytes(a));if(Links(restored,"favorites.bin").Single()!="https://example.org/"||restored.id==a.id)throw new Exception("backup");Archive(restored);Save();File.WriteAllText(local,"{");LoadState();if(state.profiles.Count!=50)throw new Exception("recuperación");
 File.WriteAllLines("perfiles.csv",new[]{"profiles,refresh_ms,private_bytes,cpu_ms,state_bytes"}.Concat(report).Concat(new[]{"OK"}));}
 static int UpdateDev(string mode){
  var exe=Path.Combine(AppDomain.CurrentDomain.BaseDirectory,"AeroUpdater.exe");
  using(var proc=Process.Start(new ProcessStartInfo(exe,mode){UseShellExecute=false})){
   if(mode=="--aero-health")return proc.WaitForExit(24000)?proc.ExitCode:1;
   return 0;
  }
 }
 [STAThread]static int Main(string[] args){
 if(args.Contains("--aero-health")){try{return UpdateDev("--aero-health");}catch{return 1;}}
 SetProcessDPIAware();using(var g=Graphics.FromHwnd(IntPtr.Zero))zoom=Math.Max(1,g.DpiX/96f);Application.EnableVisualStyles();Application.SetCompatibleTextRenderingDefault(false);
 test=args.Contains("--selftest");
 try{
 foreach(var a in args)if(a.StartsWith("--channel="))channel=a.Substring(10);
 if(!new[]{"Dev","Beta","Stable","Canary"}.Contains(channel))throw new ArgumentException("Canal desconocido");
 root=test?Path.Combine(Path.GetTempPath(),"AeroTest-"+Guid.NewGuid().ToString("N")):PathIn(PathIn(PathIn(Environment.GetFolderPath(Environment.SpecialFolder.LocalApplicationData),"Aero"),"User Data"),channel);
 if(test){root=Path.Combine(root,"Aero","User Data","Dev");channel="Dev";LoadState();Tests();return 0;}
 if(args.Contains("--guest")){Start(null,"guest");return 0;}
 if(channel=="Dev" && args.All(a=>a=="--channel=Dev"||a=="--profile-picker"||a.StartsWith("--profile-directory="))){
  try{
   string stamp=Path.Combine(root,"dev-update.check");
   if(File.GetLastWriteTimeUtc(stamp)<DateTime.UtcNow.AddHours(-6)){
    Directory.CreateDirectory(root);UpdateDev("--auto");File.WriteAllText(stamp,"");
   }
  }catch(IOException){}catch(UnauthorizedAccessException){}catch(System.ComponentModel.Win32Exception){}
 }
 using(var mutex=new Mutex(false,@"Local\AeroMotorSelector-"+channel)){
 bool locked;try{locked=mutex.WaitOne(0);}catch(AbandonedMutexException){locked=true;}
 if(!locked){FocusSelector(args);return 0;}
 LoadState();
 string dir=args.FirstOrDefault(x=>x.StartsWith("--profile-directory="));
 var p=dir==null?Last():state.profiles.First(x=>x.dir==dir.Substring(20));
 var current=state.profiles.FirstOrDefault(x=>args.Contains("--current="+x.dir))??p;
 if(args.Contains("--route=quick"))Quick(current);
 else if(args.Contains("--route=aero://settings/sync")){using(var f=new Picker())f.LocalData(current);}
 else if(args.Contains("--route=aero://settings/profile")){using(var f=new Picker())f.Edit(current);}
 else if(args.Contains("--route=aero://settings/importData"))Import(current);
 else if(args.Contains("--incognito"))Start(p,"incognito");
 else if(args.Contains("--profile-picker")||(state.picker&&dir==null))Application.Run(new Picker());
 else Start(p,"normal");
 mutex.ReleaseMutex();}
 return 0;
 }catch(Exception e){if(test)File.WriteAllText("perfiles-error.log",e.ToString());else MessageBox.Show(e.Message,"Aero");return 1;}
 finally{if(test&&root!=null){
    var sandbox=Directory.GetParent(root).Parent.Parent.FullName;
    if(Path.GetDirectoryName(sandbox)==Path.GetTempPath().TrimEnd('\\')&&Regex.IsMatch(Path.GetFileName(sandbox),@"^AeroTest-[0-9a-f]{32}$")&&Directory.Exists(sandbox))Directory.Delete(sandbox,true);
 }}
 }
}
