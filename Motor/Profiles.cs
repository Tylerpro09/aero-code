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
[assembly: System.Reflection.AssemblyVersion("0.3.1.0")]
[assembly: System.Reflection.AssemblyProduct("Aero Dev")]
class Profile {
 public string id,dir,name,color,engine,theme,avatar;
 public Profile(){}
 public Profile(string d,string n){dir=d;name=n;id=Guid.NewGuid().ToString("N");color="#16665C";engine="DuckDuckGo";theme="Sistema";}
}
class State{ public int schema=1; public bool picker=true; public int next=1;public string preferred;public List<Profile> profiles=new List<Profile>();}
class Snapshot{public int schema=1;public string channel;public Profile profile;public string[] history,favorites;}
class Picker:Form{
 static readonly JavaScriptSerializer json=new JavaScriptSerializer{MaxJsonLength=24000000};
 static string root,channel="Dev",local;
 static State state;
 static bool test;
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
 if(!guest&&mode=="normal")using(Lock(p)){}
 var info=new ProcessStartInfo(Path.Combine(AppDomain.CurrentDomain.BaseDirectory,"AeroMotor.exe")){UseShellExecute=false};
 var e=info.EnvironmentVariables;e["AERO_DEV_MODE"]=mode;e["AERO_DEV_CHANNEL"]=channel;
 e["AERO_DEV_DIR"]=guest?"":p.dir;e["AERO_DEV_NAME"]=guest?"Invitado":p.name;e["AERO_DEV_SEARCH"]=guest?"DuckDuckGo":p.engine;e["AERO_DEV_THEME"]=guest?"Sistema":p.theme;e["AERO_DEV_COLOR"]=guest?"#476583":p.color;e["AERO_DEV_URL"]=address??"aero://inicio";
 Process.Start(info);}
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
 var snap=new Snapshot{channel=channel,profile=p,history=Links(p,"history.bin"),favorites=Links(p,"favorites.bin")};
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
 static Color Ink=Color.FromArgb(21,50,66);
 static ComboBox Choose(string[] values,string current,int y){var box=new ComboBox{Left=24,Top=y,Width=306,DropDownStyle=ComboBoxStyle.DropDownList};box.Items.AddRange(values);box.SelectedIndex=Math.Max(0,Array.IndexOf(values,current));return box;}
 void Edit(Profile p){
 var creating=p==null;var current=p??new Profile("Default","");var color=ColorTranslator.FromHtml(current.color);
 using(var f=new Form{Text="Configura tu perfil de Aero",Font=Font,ClientSize=new Size(358,365),StartPosition=FormStartPosition.CenterParent,BackColor=Color.White,FormBorderStyle=FormBorderStyle.FixedDialog,MaximizeBox=false}){
 var name=new TextBox{Top=46,Left=24,Width=306,MaxLength=32,Text=current.name};
 var engine=Choose(new[]{"DuckDuckGo","Google","Bing"},current.engine,125);
 var theme=Choose(new[]{"Sistema","Claro","Oscuro"},current.theme,202);
 var paint=Btn("Color del perfil",152,()=>{});paint.Location=new Point(24,250);paint.ForeColor=Color.White;paint.BackColor=color;
 paint.Click+=(s,e)=>{using(var d=new ColorDialog{Color=color})if(d.ShowDialog()==DialogResult.OK)paint.BackColor=color=d.Color;};
 var save=Btn("Guardar",142,()=>{if(name.Text.Trim().Length==0)throw new InvalidDataException("Escribe un nombre.");
 if(creating)p=Add(name.Text.Trim());p.name=name.Text.Trim();p.engine=engine.Text;p.theme=theme.Text;p.color=String.Format("#{0:X2}{1:X2}{2:X2}",color.R,color.G,color.B);Save();f.DialogResult=DialogResult.OK;});
 save.Location=new Point(188,305);save.BackColor=Color.Teal;save.ForeColor=Color.White;f.AcceptButton=save;
 f.Controls.AddRange(new Control[]{name,engine,theme,paint,save});
 int y=18;foreach(var t in new[]{"Nombre local","Buscador","Tema de lectura"}){f.Controls.Add(new Label{Left=24,Top=y,AutoSize=true,Text=t});y+=78;}
 f.ShowDialog(this);RefreshCards();}}
 void ChooseAvatar(Profile p){
 using(var pick=new OpenFileDialog{Filter="Imagen|*.png;*.jpg;*.jpeg;*.bmp"}){
 if(pick.ShowDialog()!=DialogResult.OK)return;
 if(new FileInfo(pick.FileName).Length>4194304)throw new InvalidDataException("Imagen mayor de 4 MiB.");
 using(var img=Image.FromFile(pick.FileName))using(var b=new Bitmap(64,64))using(var g=Graphics.FromImage(b))using(var data=new MemoryStream()){
 g.DrawImage(img,new Rectangle(0,0,64,64));b.Save(data,System.Drawing.Imaging.ImageFormat.Png);p.avatar=Convert.ToBase64String(data.ToArray());Save();RefreshCards();}}}
 void ProfileMenu(Profile p,Button b){
 var menu=new ContextMenuStrip();
 Action<string,Action> add=(name,act)=>menu.Items.Add(name,null,(s,e)=>Safe(act));
 add("Personalizar",()=>Edit(p));add("Cambiar avatar",()=>ChooseAvatar(p));if(p.avatar!=null)add("Usar inicial",()=>{p.avatar=null;Save();RefreshCards();});add("Predeterminado",()=>{state.preferred=p.id;Save();RefreshCards();});
 if(state.profiles.IndexOf(p)>0){
 add("Mover al inicio",()=>MoveProfile(p,0));
 add("Mover antes",()=>MoveProfile(p,state.profiles.IndexOf(p)-1));}
 if(state.profiles.Last()!=p)add("Mover después",()=>MoveProfile(p,state.profiles.IndexOf(p)+1));
 add("Acceso directo",()=>Shortcut(p));add("Copia cifrada del perfil cerrado",()=>Backup(p));
 add("Duplicar perfil cerrado",()=>{FromSnapshot(SnapshotBytes(p));filter.Clear();RefreshCards();});
 add("Incógnito",()=>Start(p,"incognito"));
 add("Importar favoritos HTML",()=>{Import(p);});add("Exportar favoritos",()=>Export(p));
 add("Eliminar y mover a la papelera",()=>{if(MessageBox.Show("¿Mover "+p.name+" y sus datos a la papelera de Aero?","Confirmar",MessageBoxButtons.YesNo)==DialogResult.Yes){Archive(p);RefreshCards();}});
 menu.Show(b,0,b.Height);}
 void RefreshCards(){
 cards.SuspendLayout();while(cards.Controls.Count>0)cards.Controls[0].Dispose();
 foreach(var p in state.profiles){
 if(p.name.IndexOf(filter.Text.Trim(),StringComparison.CurrentCultureIgnoreCase)<0)continue;
 var color=ColorTranslator.FromHtml(p.color);
 var card=new Panel{Size=new Size(216,156),Margin=new Padding(7),BackColor=Color.White};
 Action open=()=>{Start(p,"normal");Close();};
 var avatar=Btn("",62,open);avatar.Location=new Point(77,10);avatar.Height=62;
 avatar.Paint+=(s,e)=>{e.Graphics.SmoothingMode=System.Drawing.Drawing2D.SmoothingMode.AntiAlias;using(var brush=new SolidBrush(color))e.Graphics.FillEllipse(brush,2,2,58,58);
 if(p.avatar!=null){using(var stream=new MemoryStream(Convert.FromBase64String(p.avatar)))using(var img=Image.FromStream(stream))using(var shape=new System.Drawing.Drawing2D.GraphicsPath()){shape.AddEllipse(3,3,56,56);e.Graphics.SetClip(shape);e.Graphics.DrawImage(img,3,3,56,56);e.Graphics.ResetClip();}return;}using(var font=new Font("Segoe UI",19,FontStyle.Bold))TextRenderer.DrawText(e.Graphics,System.Globalization.StringInfo.GetNextTextElement(p.name).ToUpperInvariant(),font,avatar.ClientRectangle,color.GetBrightness()>.68?Ink:Color.White,TextFormatFlags.HorizontalCenter|TextFormatFlags.VerticalCenter);};
 var more=Btn("•••",48,()=>{});more.Location=new Point(166,2);more.Click+=(s,e)=>ProfileMenu(p,more);
 var name=Btn(p.name.Replace("&","&&"),206,open);name.Location=new Point(5,76);
 var title=new Label{Left=4,Top=113,Width=208,Height=30,TextAlign=ContentAlignment.MiddleCenter,ForeColor=Color.SlateGray,Text=p.id==state.preferred?"Predeterminado":"Local · "+p.engine};
 card.Controls.AddRange(new Control[]{avatar,more,name,title});cards.Controls.Add(card);}
 var trash=PathIn(root,"Papelera");
 if(filter.Text.Trim().Length==0&&Directory.Exists(trash))foreach(var path in Directory.GetDirectories(trash)){
 string id=Path.GetFileName(path);if(!Regex.IsMatch(id,"^[0-9a-f]{32}$"))continue;
 var f=PathIn(PathIn(trash,id),"profile.json");if(!File.Exists(f))continue;
 var profile=json.Deserialize<Profile>(File.ReadAllText(f));
 cards.Controls.Add(Btn("Restaurar "+profile.name,210,()=>{Restore(id);RefreshCards();}));}
 if(cards.Controls.Count==0)cards.Controls.Add(new Label{Text="No hay perfiles que coincidan.",AutoSize=true,ForeColor=Ink});
 cards.ResumeLayout();}
 Picker(){
 Icon=System.Drawing.Icon.ExtractAssociatedIcon(Application.ExecutablePath);
 Text="Aero · "+channel;BackColor=Color.FromArgb(240,246,248);Font=new Font("Segoe UI",10);ClientSize=new Size(770,540);MinimumSize=Size;StartPosition=FormStartPosition.CenterScreen;
 var head=new Label{Text="¿Quién está usando Aero?",AutoSize=true,Font=new Font("Segoe UI",20,FontStyle.Bold),ForeColor=Ink,Location=new Point(30,26)};
 cards=new FlowLayoutPanel{Bounds=new Rectangle(26,90,720,368),AutoScroll=true,Anchor=AnchorStyles.Left|AnchorStyles.Right|AnchorStyles.Top|AnchorStyles.Bottom};
 show=new CheckBox{Text="Mostrar al iniciar Aero",Checked=state.picker,AutoSize=true,Left=34,Top=486,Anchor=AnchorStyles.Left|AnchorStyles.Bottom};
 show.CheckedChanged+=(s,e)=>Safe(()=>{state.picker=show.Checked;Save();});
 var recover=Btn("Restaurar copia",152,Recover);recover.Location=new Point(250,480);recover.Anchor=AnchorStyles.Right|AnchorStyles.Bottom;Controls.Add(recover);var guest=Btn("Invitado",122,()=>{Start(null,"guest");Close();});guest.Location=new Point(426,480);
 var create=Btn("+ Añadir perfil",164,()=>Edit(null));create.Location=new Point(566,480);create.BackColor=Color.Teal;create.ForeColor=Color.White;
 create.Anchor=guest.Anchor=AnchorStyles.Right|AnchorStyles.Bottom;
 var label=new Label{Text="Buscar",AutoSize=true,Left=456,Top=38,ForeColor=Ink,Anchor=AnchorStyles.Top|AnchorStyles.Right};
 filter.TextChanged+=(s,e)=>Safe(RefreshCards);
 filter.KeyDown+=(s,e)=>{if(e.KeyCode==Keys.Escape){filter.Clear();e.SuppressKeyPress=true;}};
 Controls.AddRange(new Control[]{head,cards,show,guest,create,label,filter});RefreshCards();}
 static void Quick(Profile p){
 using(var menu=new Form{Text="Tú y Aero",FormBorderStyle=FormBorderStyle.FixedToolWindow,StartPosition=FormStartPosition.Manual,ClientSize=new Size(324,416),BackColor=Color.FromArgb(240,246,248),Font=new Font("Segoe UI",10),ShowInTaskbar=false}){
 var pos=Cursor.Position;var work=Screen.FromPoint(pos).WorkingArea;menu.Location=new Point(Math.Max(work.Left,Math.Min(work.Right-menu.Width,pos.X-menu.Width)),Math.Max(work.Top,Math.Min(work.Bottom-menu.Height,pos.Y+6)));
 var flow=new FlowLayoutPanel{Dock=DockStyle.Fill,AutoScroll=true,Padding=new Padding(8)};
 menu.Controls.Add(flow);flow.Controls.Add(new Label{Text=p.name+"  ·  "+channel+"  ·  Local",Width=288,Height=40,ForeColor=ColorTranslator.FromHtml(p.color),TextAlign=ContentAlignment.MiddleLeft});
 int next=0;
 Action<string,Action> add=(t,act)=>flow.Controls.Add(Btn(t,280,act));
 add("Personalizar",()=>{next=1;menu.Close();});add("Administrar perfiles",()=>{next=2;menu.Close();});add("+ Añadir perfil",()=>{next=3;menu.Close();});
 add("Abrir invitado",()=>{Start(null,"guest");menu.Close();});
 add("Datos locales y Aero Sync",()=>{next=4;menu.Close();});
 add("Abrir incógnito",()=>{Start(p,"incognito");menu.Close();});
 foreach(var q in state.profiles.Where(x=>x.id!=p.id))add("Abrir "+q.name,()=>{Start(q,"normal");menu.Close();});
 menu.Deactivate+=(s,e)=>menu.Close();menu.KeyDown+=(s,e)=>{if(e.KeyCode==Keys.Escape)menu.Close();};menu.KeyPreview=true;menu.ShowDialog();
 if(next!=0)using(var f=new Picker()){if(next==1)f.Edit(p);else if(next==3)f.Edit(null);else if(next==4)f.LocalData(p);else f.ShowDialog();}}}
 void LocalData(Profile p){
 using(var f=new Form{Text="Tú y Aero · "+channel,Font=new Font("Segoe UI",10),ClientSize=new Size(440,270),StartPosition=FormStartPosition.CenterScreen,FormBorderStyle=FormBorderStyle.FixedDialog,MaximizeBox=false,Icon=Icon}){
 var info=new Label{Left=20,Top=18,Width=400,Height=138,UseMnemonic=false,Text=p.name+" · Solo en este equipo\r\n\r\nAero Sync está desconectado. Las copias se cifran para este usuario de Windows y este canal. Cierra el perfil antes de crear una copia. Restaurar crea un perfil nuevo."};
 var save=Btn("Crear copia",185,()=>Backup(p));save.Location=new Point(20,160);
 var restore=Btn("Restaurar copia",185,Recover);restore.Location=new Point(225,160);
 var export=Btn("Exportar favoritos HTML",390,()=>Export(p));export.Location=new Point(20,205);
 f.Controls.AddRange(new Control[]{info,save,restore,export});f.ShowDialog();}}
 static void Tests(){
 var report=new List<string>();var sw=Stopwatch.StartNew();
 using(var f=new Picker()){f.Show();Application.DoEvents();foreach(var n in new[]{1,5,10,20,50}){
 while(state.profiles.Count<n)Add("Persona "+state.profiles.Count);
 var cpu=Process.GetCurrentProcess().TotalProcessorTime;var t=Stopwatch.StartNew();LoadState();f.RefreshCards();Application.DoEvents();t.Stop();
 var proc=Process.GetCurrentProcess();report.Add(String.Join(",",n,t.ElapsedMilliseconds,proc.PrivateMemorySize64,(proc.TotalProcessorTime-cpu).TotalMilliseconds.ToString("F0"),new FileInfo(local).Length));}
 var last=state.profiles.Last();f.MoveProfile(last,0);LoadState();
 if(state.profiles[0].id!=last.id)throw new Exception("orden");
 f.filter.Text="PERSONA 49";if(f.cards.Controls.Count!=1||!(f.cards.Controls[0] is Panel))throw new Exception("busqueda");
 f.filter.Clear();f.MoveProfile(state.profiles[0],49);LoadState();
 if(state.profiles.Last().id!=last.id||f.cards.Controls.Count!=50)throw new Exception("persistencia");
 f.Close();}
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
 [STAThread]static int Main(string[] args){
 Application.EnableVisualStyles();Application.SetCompatibleTextRenderingDefault(false);
 test=args.Contains("--selftest");
 try{
 foreach(var a in args)if(a.StartsWith("--channel="))channel=a.Substring(10);
 if(!new[]{"Dev","Beta","Stable","Canary"}.Contains(channel))throw new ArgumentException("Canal desconocido");
 root=test?Path.Combine(Path.GetTempPath(),"AeroTest-"+Guid.NewGuid().ToString("N")):PathIn(PathIn(PathIn(Environment.GetFolderPath(Environment.SpecialFolder.LocalApplicationData),"Aero"),"User Data"),channel);
 if(test){LoadState();Tests();return 0;}
 if(args.Contains("--guest")){Start(null,"guest");return 0;}
 using(var mutex=new Mutex(false,@"Local\AeroMotorSelector-"+channel)){
 bool locked;try{locked=mutex.WaitOne(0);}catch(AbandonedMutexException){locked=true;}
 if(!locked){MessageBox.Show("El selector de Aero ya está abierto.");return 1;}
 LoadState();
 string dir=args.FirstOrDefault(x=>x.StartsWith("--profile-directory="));
 var p=dir==null?state.profiles.First(x=>x.id==state.preferred):state.profiles.First(x=>x.dir==dir.Substring(20));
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
 finally{if(test&&root!=null&&Path.GetDirectoryName(root)==Path.GetTempPath().TrimEnd('\\')&&Regex.IsMatch(Path.GetFileName(root),@"^AeroTest-[0-9a-f]{32}$")&&Directory.Exists(root))Directory.Delete(root,true);}
 }
}
