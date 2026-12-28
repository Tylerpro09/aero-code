using System;
using System.Drawing;
using System.Drawing.Drawing2D;
using System.Windows.Forms;
using System.Text;
using System.Text.RegularExpressions;
using System.IO;
using System.Linq;
using System.Diagnostics;
using System.Runtime.InteropServices;
using System.Security.Cryptography;
using System.Collections.Generic;

partial class Picker {
 static readonly bool Night=IsDark();
 static bool IsDark(){
    try{return 0.Equals(Microsoft.Win32.Registry.GetValue(@"HKEY_CURRENT_USER\Software\Microsoft\Windows\CurrentVersion\Themes\Personalize","AppsUseLightTheme",1));}
    catch{return false;}
 }
 static Color Paper=Night?Color.FromArgb(26,30,36):Color.FromArgb(247,249,252);
 static Color Surface=Night?Color.FromArgb(39,45,54):Color.White;
 static Color Line=Night?Color.FromArgb(66,76,87):Color.FromArgb(217,226,234);
 static Color Muted=Night?Color.FromArgb(182,195,209):Color.FromArgb(83,103,123);
 static Color Accent=Night?Color.FromArgb(104,219,197):Color.FromArgb(0,109,97);
 static Color Ink=Night?Color.WhiteSmoke:Color.FromArgb(25,44,60);
 static float zoom=1;
 static int D(int n){return (int)Math.Round(n*zoom);}
 static void Fit(Form f){
    f.AutoScaleMode=AutoScaleMode.None;f.BackColor=Paper;f.ForeColor=Ink;
    foreach(Control c in f.Controls)if(c is TextBox||c is ComboBox){c.BackColor=Surface;c.ForeColor=Ink;}
    if(zoom!=1)f.Scale(new SizeF(zoom,zoom));
    var work=Screen.FromPoint(Cursor.Position).WorkingArea;
    if(f.FormBorderStyle==FormBorderStyle.FixedDialog&&(f.Width>work.Width||f.Height>work.Height)){
        f.AutoScroll=true;f.AutoScrollMinSize=f.ClientSize;
        f.Size=new Size(Math.Min(f.Width+SystemInformation.VerticalScrollBarWidth,work.Width),Math.Min(f.Height,work.Height));
    }
 }
 static Label Caption(string text,int x,int y,int width,int height,float size=10,bool bold=false){
    return new Label{Bounds=new Rectangle(x,y,width,height),Text=text,UseMnemonic=false,AutoEllipsis=true,TextAlign=ContentAlignment.MiddleCenter,Font=new Font("Segoe UI",size,bold?FontStyle.Bold:FontStyle.Regular),ForeColor=bold?Ink:Muted};
 }
 static Form Dialog(string title,int w,int h){
    return new Form{Text=title,AutoScaleMode=AutoScaleMode.None,Font=new Font("Segoe UI",10),FormBorderStyle=FormBorderStyle.FixedDialog,MaximizeBox=false,MinimizeBox=false,StartPosition=FormStartPosition.CenterScreen,BackColor=Paper,ForeColor=Ink,ClientSize=new Size(w,h),Icon=System.Drawing.Icon.ExtractAssociatedIcon(Application.ExecutablePath)};
 }
 static Color Tint(Color a,Color b,float v){
    return Color.FromArgb((int)(a.R+(b.R-a.R)*v),(int)(a.G+(b.G-a.G)*v),(int)(a.B+(b.B-a.B)*v));
 }
 static GraphicsPath Round(Rectangle r,int radius){
    var p=new GraphicsPath();int d=radius*2;
    p.AddArc(r.X,r.Y,d,d,180,90);p.AddArc(r.Right-d,r.Y,d,d,270,90);
    p.AddArc(r.Right-d,r.Bottom-d,d,d,0,90);p.AddArc(r.X,r.Bottom-d,d,d,90,90);p.CloseFigure();return p;
 }
 static void DrawFace(Graphics g,Rectangle r,Profile p){
    var c=p==null?Accent:ColorTranslator.FromHtml(p.color);
    g.SmoothingMode=SmoothingMode.AntiAlias;
    using(var brush=new SolidBrush(c))g.FillEllipse(brush,r);
    if(p!=null&&!String.IsNullOrEmpty(p.avatar)){
        var stateG=g.Save();
        try{using(var m=new MemoryStream(Convert.FromBase64String(p.avatar)))
        using(var img=Image.FromStream(m))using(var clip=new GraphicsPath()){
            clip.AddEllipse(r);g.SetClip(clip,CombineMode.Intersect);g.InterpolationMode=InterpolationMode.HighQualityBicubic;g.DrawImage(img,r);return;
        }}catch(ArgumentException){}catch(FormatException){}finally{g.Restore(stateG);}
    }
    var symbol=p==null?"+":System.Globalization.StringInfo.GetNextTextElement(p.name).ToUpperInvariant();
    using(var font=new Font("Segoe UI",r.Height*(p==null?.66f:.42f),FontStyle.Regular,GraphicsUnit.Pixel))
    TextRenderer.DrawText(g,symbol,font,r,(c.R*299+c.G*587+c.B*114)>154000?Color.FromArgb(20,28,36):Color.White,TextFormatFlags.NoPadding|TextFormatFlags.HorizontalCenter|TextFormatFlags.VerticalCenter|TextFormatFlags.NoPrefix);
 }
 class Tile:Button{
    internal Profile Person;
    internal bool Compact,Primary,Plain;
    float over,from,target;
    readonly Stopwatch time=new Stopwatch();
    readonly Timer animation=new Timer{Interval=15};
    public Tile(){
        SetStyle(ControlStyles.UserPaint|ControlStyles.OptimizedDoubleBuffer|ControlStyles.ResizeRedraw,true);
        FlatStyle=FlatStyle.Flat;FlatAppearance.BorderSize=0;Cursor=Cursors.Hand;Font=new Font("Segoe UI",10);
        animation.Tick+=(s,e)=>{float t=Math.Min(1,time.ElapsedMilliseconds/150f);over=from+(target-from)*t*(2-t);if(t>=1)animation.Stop();Invalidate();};
    }
    void Animate(float v){from=over;target=v;time.Restart();animation.Start();}
    protected override void OnMouseEnter(EventArgs e){base.OnMouseEnter(e);Animate(1);}
    protected override void OnMouseLeave(EventArgs e){base.OnMouseLeave(e);Animate(0);}
    protected override void Dispose(bool disposing){if(disposing)animation.Dispose();base.Dispose(disposing);}
    protected override void OnPaint(PaintEventArgs e){
        var g=e.Graphics;g.SmoothingMode=SmoothingMode.AntiAlias;
        g.Clear(Parent is Tile?Surface:Parent==null?Paper:Parent.BackColor);
        var c=Person==null?Accent:ColorTranslator.FromHtml(Person.color);
        var r=new Rectangle(1,1,Width-3,Height-3);
        if(r.Width<8||r.Height<8)return;
        using(var path=Round(r,Math.Max(1,Math.Min(D(Plain||Compact?10:17),r.Height/2))))
        using(var fill=new SolidBrush(Primary?Tint(Color.FromArgb(0,106,96),Color.Black,.12f*over):Tint(Surface,c,over*.12f)))
        using(var border=new Pen(Focused?Accent:Tint(Parent is Tile?Surface:Line,c,over),Focused?D(2):1)){
           g.FillPath(fill,path);g.DrawPath(border,path);
        }
        var flags=TextFormatFlags.SingleLine|TextFormatFlags.EndEllipsis|TextFormatFlags.VerticalCenter|TextFormatFlags.NoPrefix;
        var textBox=ClientRectangle;
        if(!Plain){
           int side=Compact?Height*2/3:Height*44/100;
           DrawFace(g,new Rectangle(Compact?Height/5:(Width-side)/2,Compact?(Height-side)/2:Height/5,side,side),Person);
           if(Compact)textBox=new Rectangle(Height,0,Width-Height-6,Height);
           else textBox=new Rectangle(8,Height*66/100,Width-16,Height*28/100);
        }
        if(!Compact)flags|=TextFormatFlags.HorizontalCenter;
        TextRenderer.DrawText(g,Text,Font,textBox,Primary?Color.White:Ink,flags);
    }
 }
 static Tile ActionButton(string text,int x,int y,int w,Action action,bool primary=false){
    var b=new Tile{Text=text,AccessibleName=text,Plain=true,Primary=primary,Bounds=new Rectangle(x,y,w,40)};
    b.Click+=(s,e)=>Safe(action);return b;
 }
 static void Alert(string message){MessageBox.Show(message,"Aero · Perfiles",MessageBoxButtons.OK,MessageBoxIcon.Information);}
 [DllImport("user32.dll")]static extern bool SetProcessDPIAware();
 [DllImport("user32.dll",CharSet=CharSet.Unicode)]static extern IntPtr GetProp(IntPtr h,string key);
 [DllImport("user32.dll")]static extern bool ShowWindow(IntPtr h,int cmd);
 [DllImport("user32.dll")]static extern bool IsIconic(IntPtr h);
 [DllImport("user32.dll")]static extern bool SetForegroundWindow(IntPtr h);
 [DllImport("user32.dll")]static extern bool PostMessage(IntPtr h,int msg,IntPtr w,IntPtr l);
 [DllImport("user32.dll",CharSet=CharSet.Unicode)]static extern IntPtr FindWindowEx(IntPtr parent,IntPtr after,string cls,string title);
 static IntPtr WindowFor(Profile p){
    if(test&&testBrowser==null)return IntPtr.Zero;
    IntPtr h=IntPtr.Zero;
    while((h=FindWindowEx(IntPtr.Zero,h,"AeroNative26",null))!=IntPtr.Zero)
        if(GetProp(h,"AeroDev."+channel+"."+p.dir)!=IntPtr.Zero){
            if(test){uint pid;GetWindowThreadProcessId(h,out pid);if(pid!=testBrowser.Id)continue;}
            return h;
        }
    return IntPtr.Zero;
 }
 [DllImport("user32.dll")]static extern uint GetWindowThreadProcessId(IntPtr h,out uint pid);
 static void ActivateWindow(IntPtr h){if(IsIconic(h))ShowWindow(h,9);SetForegroundWindow(h);}
 static void Badge(Profile p){
    var bytes=Encoding.UTF8.GetBytes(p.name.Replace("\n"," ").Replace("\r"," ")+"\n"+p.color+"\n");
    if(!String.IsNullOrEmpty(p.avatar))bytes=bytes.Concat(Convert.FromBase64String(p.avatar)).ToArray();
    var f=PathIn(Dir(p),"profile.badge");
    if(!File.Exists(f)||!File.ReadAllBytes(f).SequenceEqual(bytes))Atomic(f,bytes);
    var h=WindowFor(p);if(h!=IntPtr.Zero)PostMessage(h,0x8012,IntPtr.Zero,IntPtr.Zero);
 }
 static void Remember(Profile p){if(state.last!=p.id){state.last=p.id;Save();}}
 static Profile Last(){return state.profiles.FirstOrDefault(p=>p.id==state.last)??state.profiles.First(p=>p.id==state.preferred);}

 static string AccountFile(string user){
    var folder=PathIn(root,"Accounts");Directory.CreateDirectory(folder);
    using(var hash=SHA256.Create())return PathIn(folder,BitConverter.ToString(hash.ComputeHash(Encoding.UTF8.GetBytes(user.Trim().Normalize().ToUpperInvariant()))).Replace("-","")+".dat");
 }
 static void Authenticate(string user,string password,bool create){
    if(String.IsNullOrWhiteSpace(user)||user.Length>48||user.Any(Char.IsControl)||password.Length<8||password.Length>128)
        throw new ArgumentException("Escribe un nombre y una contraseña de 8 a 128 caracteres.");
    string path=AccountFile(user);
    byte[] salt=new byte[16],record=null;
    if(create){
        if(File.Exists(path))throw new IOException("La cuenta ya existe. Usa Iniciar sesión.");
        using(var rng=RandomNumberGenerator.Create())rng.GetBytes(salt);
    }else{
        if(!File.Exists(path))throw new IOException("Cuenta local o contraseña incorrecta.");
        record=ProtectedData.Unprotect(File.ReadAllBytes(path),null,DataProtectionScope.CurrentUser);
        if(record.Length!=48)throw new InvalidDataException();
        Buffer.BlockCopy(record,0,salt,0,16);
    }
    using(var kdf=new Rfc2898DeriveBytes(password,salt,600000,HashAlgorithmName.SHA256)){
        var key=kdf.GetBytes(32);
        try{
            if(create){
                var payload=ProtectedData.Protect(salt.Concat(key).ToArray(),null,DataProtectionScope.CurrentUser);
                using(var stream=new FileStream(path,FileMode.CreateNew,FileAccess.Write,FileShare.None))stream.Write(payload,0,payload.Length);
            }else{
                int diff=0;for(int i=0;i<32;i++)diff|=key[i]^record[16+i];
                if(diff!=0)throw new UnauthorizedAccessException("Cuenta local o contraseña incorrecta.");
            }
        }finally{Array.Clear(key,0,key.Length);}
    }
 }
 static string Login(){
    using(var f=Dialog("Cuenta local de Aero",420,352)){
        var user=new TextBox{Bounds=new Rectangle(40,92,340,32),MaxLength=48,AccessibleName="Nombre de cuenta"};
        var pass=new TextBox{Bounds=new Rectangle(40,154,340,32),MaxLength=128,UseSystemPasswordChar=true,AccessibleName="Contraseña"};
        var create=new CheckBox{Text="Crear una cuenta en este equipo",AutoSize=true,Left=40,Top=198};
        var status=Caption("Sin conexión a la nube · Solo para "+channel,12,227,396,50);
        var ok=ActionButton("Iniciar sesión",40,285,340,()=>{},true);
        create.CheckedChanged+=(s,e)=>ok.Text=create.Checked?"Crear cuenta":"Iniciar sesión";
        ok.Click+=async(s,e)=>{
            string u=user.Text.Trim(),secret=pass.Text;bool register=create.Checked;
            pass.Clear();ok.Enabled=create.Enabled=user.Enabled=pass.Enabled=false;status.Text="Verificando…";
            try{
                await System.Threading.Tasks.Task.Run(()=>Authenticate(u,secret,register));
                f.Tag=u;f.DialogResult=DialogResult.OK;
            }catch(Exception ex){status.Text=ex.Message;}
            finally{ok.Enabled=create.Enabled=user.Enabled=pass.Enabled=true;}
        };
        f.FormClosing+=(s,e)=>{if(!ok.Enabled&&f.Tag==null)e.Cancel=true;};
        f.Controls.AddRange(new Control[]{Caption("Cuenta local de Aero",10,12,400,42,16,true),Caption("Nombre de cuenta",40,60,340,26),user,Caption("Contraseña · mínimo 8 caracteres",40,124,340,26),pass,create,status,ok});
        f.AcceptButton=ok;Fit(f);return f.ShowDialog()==DialogResult.OK?(string)f.Tag:null;
    }
 }
 static string Account(Profile p){return String.IsNullOrEmpty(p.account)?"Sin cuenta · Solo local":p.account+" · Cuenta local";}
 static void Manage(Profile p){
    using(var f=Dialog("Administrar cuenta",430,275)){
        bool linked=!String.IsNullOrEmpty(p.account);
        var change=ActionButton(linked?"Cerrar sesión":"Iniciar sesión",30,145,370,()=>{
            var user=linked?null:Login();if(!linked&&user==null)return;
            p.account=user;Save();f.Close();
        },true);
        f.Controls.AddRange(new Control[]{Caption(Account(p),10,15,410,45,14,true),Caption("Esta cuenta identifica el perfil en este equipo. No bloquea el acceso al perfil ni sincroniza datos en la nube.",25,58,380,74),change,
            ActionButton("Datos locales y copias",30,197,370,()=>{using(var host=new Picker())host.LocalData(p);})});
        Fit(f);f.ShowDialog();
    }
 }
 static string ToAvatar(Image image){
    using(var b=new Bitmap(64,64))using(var g=Graphics.FromImage(b))using(var data=new MemoryStream()){
        int d=Math.Min(image.Width,image.Height);
        g.Clear(Color.White);g.InterpolationMode=InterpolationMode.HighQualityBicubic;
        g.DrawImage(image,new Rectangle(0,0,64,64),(image.Width-d)/2,(image.Height-d)/2,d,d,GraphicsUnit.Pixel);
        b.Save(data,System.Drawing.Imaging.ImageFormat.Png);return Convert.ToBase64String(data.ToArray());
    }
 }
 static string Symbol(string glyph,Color bg){
    using(var b=new Bitmap(64,64))using(var g=Graphics.FromImage(b))using(var font=new Font("Segoe UI Symbol",32,GraphicsUnit.Pixel)){
        g.Clear(bg);TextRenderer.DrawText(g,glyph,font,new Rectangle(0,0,64,64),Color.White,TextFormatFlags.VerticalCenter|TextFormatFlags.HorizontalCenter);return ToAvatar(b);
    }
 }
 void NewProfile(){
    string user=null;
    using(var f=Dialog("Añadir perfil",480,330)){
        var login=ActionButton("Iniciar sesión",65,184,350,()=>{user=Login();if(user!=null)f.DialogResult=DialogResult.OK;},true);
        var skip=ActionButton("Continuar sin una cuenta",65,237,350,()=>f.DialogResult=DialogResult.OK);
        f.Controls.AddRange(new Control[]{Caption("AERO   /   DEV",15,20,450,32,10,true),Caption("Configura tu nuevo perfil de Aero",5,60,470,58,16,true),Caption("Tus favoritos y tu historial se guardan por separado en este equipo.",45,116,390,56),login,skip});
        Fit(f);if(f.ShowDialog()!=DialogResult.OK)return;
    }
    Editor(null,user,false);
 }
 void Edit(Profile p){if(p==null)NewProfile();else Editor(p,null,false);}
 static Profile CommitProfile(Profile original,Profile draft){
    var n=draft.name.Trim();
    if(n.Length<1||n.Length>48||n.Any(Char.IsControl))throw new InvalidDataException("Escribe un nombre de 1 a 48 caracteres.");
    var p=original??Add(n);
    p.name=n;p.color=draft.color;p.engine=draft.engine;p.theme=draft.theme;p.avatar=draft.avatar;p.account=draft.account;
    Save();Badge(p);return p;
 }
 void Editor(Profile p,string user,bool personal){
    bool creating=p==null;
    var draft=creating?new Profile("Default",user??""):json.Deserialize<Profile>(json.Serialize(p));
    if(creating)draft.account=user;
    using(var f=Dialog(creating?"Configura tu nuevo perfil de Aero":"Editar perfil",470,500)){
        var name=new TextBox{Text=draft.name,MaxLength=48,Bounds=new Rectangle(50,140,370,30),AccessibleName="Nombre del perfil"};
        var preview=new Panel{Bounds=new Rectangle(195,14,80,80),BackColor=Paper};
        preview.Paint+=(s,e)=>{if(String.IsNullOrWhiteSpace(draft.name))draft.name="A";DrawFace(e.Graphics,preview.ClientRectangle,draft);};
        name.TextChanged+=(s,e)=>{draft.name=name.Text;preview.Invalidate();};
        var engine=Choose(new[]{"DuckDuckGo","Google","Bing"},draft.engine,380);engine.SetBounds(50,374,177,32);
        var theme=Choose(new[]{"Sistema","Claro","Oscuro"},draft.theme,380);theme.SetBounds(243,374,177,32);
        var picture=ActionButton("Imagen personalizada",227,235,193,()=>{
            using(var pick=new OpenFileDialog{Filter="Imagen|*.png;*.jpg;*.jpeg;*.bmp"}){
                if(pick.ShowDialog()!=DialogResult.OK)return;
                if(new FileInfo(pick.FileName).Length>4194304)throw new InvalidDataException("Máximo 4 MiB.");
                using(var img=Image.FromFile(pick.FileName))draft.avatar=ToAvatar(img);
                preview.Invalidate();
            }
        });
        f.Controls.AddRange(new Control[]{name,preview,Caption("Nombre del perfil",45,102,380,30),picture,
            ActionButton("Usar inicial",50,235,166,()=>{draft.avatar=null;preview.Invalidate();})});
        int x=50;
        foreach(var glyph in new[]{"★","☀","♞","♥","☁","♫"}){
            var btn=ActionButton(glyph,x,182,55,()=>{draft.avatar=Symbol(glyph,ColorTranslator.FromHtml(draft.color));preview.Invalidate();});
            btn.AccessibleName="Avatar "+glyph;f.Controls.Add(btn);x+=63;
        }
        x=50;
        foreach(var hex in new[]{"#16665C","#2962AB","#874BAB","#C03F66","#A95017","#394658"}){
            var swatch=new Button{Bounds=new Rectangle(x,292,35,35),BackColor=ColorTranslator.FromHtml(hex),FlatStyle=FlatStyle.Flat,AccessibleName="Color "+hex,Cursor=Cursors.Hand};
            swatch.Click+=(s,e)=>{draft.color=hex;preview.Invalidate();};f.Controls.Add(swatch);x+=42;
        }
        var save=ActionButton(creating?"Crear y abrir":"Guardar",243,432,177,()=>{
            draft.name=name.Text;draft.engine=engine.Text;draft.theme=theme.Text;
            var saved=CommitProfile(p,draft);filter.Clear();RefreshCards();f.Tag=saved;f.DialogResult=DialogResult.OK;
        },true);
        f.Controls.AddRange(new Control[]{ActionButton("Otro color",305,290,115,()=>{
            using(var d=new ColorDialog{Color=ColorTranslator.FromHtml(draft.color)})if(d.ShowDialog()==DialogResult.OK){
                draft.color=String.Format("#{0:X2}{1:X2}{2:X2}",d.Color.R,d.Color.G,d.Color.B);preview.Invalidate();}
        }),Caption("Buscador",50,343,177,26),Caption("Tema de lectura",243,343,177,26),engine,theme,
            ActionButton("Cancelar",50,432,177,()=>f.Close()),save});
        f.AcceptButton=save;f.Shown+=(s,e)=>{if(personal)picture.Focus();else name.Focus();};
        Fit(f);if(f.ShowDialog()==DialogResult.OK&&creating){Start((Profile)f.Tag,"normal");if(Visible)Close();}
    }
 }

 static void FocusSelector(string[] args){
    var h=FindWindowEx(IntPtr.Zero,IntPtr.Zero,null,"Aero · "+channel+" · Perfiles");
    if(h==IntPtr.Zero)return;
    ActivateWindow(h);
    bool quick=args.Contains("--route=quick");
    string prefix=quick?"--current=":"--profile-directory=";
    string raw=args.FirstOrDefault(x=>x.StartsWith(prefix,StringComparison.Ordinal));
    if(raw==null)return;
    string dir=raw.Substring(prefix.Length);
    if(!Regex.IsMatch(dir,@"\A(Default|Profile [1-9][0-9]{0,7})\z"))return;
    int index=dir=="Default"?0:Int32.Parse(dir.Substring(8));
    PostMessage(h,0x8019,(IntPtr)index,(IntPtr)(quick?1:0));
 }
 protected override void WndProc(ref Message m){
    if(m.Msg==0x8019&&Enabled&&Visible&&!test){
        string dir=m.WParam==IntPtr.Zero?"Default":"Profile "+m.WParam.ToInt64();
        var p=state.profiles.FirstOrDefault(x=>x.dir==dir);
        if(p!=null){
            bool quick=m.LParam!=IntPtr.Zero;
            BeginInvoke(new Action(()=>Safe(()=>{
                if(quick){Quick(p);RefreshCards();}
                else{Start(p,"normal");Close();}
            })));
        }
        return;
    }
    base.WndProc(ref m);
 }
 void Card(Profile p){
    bool add=p==null;
    var tile=new Tile{Width=D(164),Height=D(156),Margin=new Padding(D(6)),Person=p,Text=add?"Añadir perfil":p.name,AccessibleName=add?"Añadir perfil":p.name};
    tile.Click+=(s,e)=>Safe(()=>{if(add)NewProfile();else{Start(p,"normal");Close();}});
    if(!add){
        var more=ActionButton("⋮",0,0,32,()=>{});
        more.Bounds=new Rectangle(tile.Width-D(39),D(6),D(32),D(30));
        more.Anchor=AnchorStyles.Top|AnchorStyles.Right;more.AccessibleName="Opciones de "+p.name;
        more.Font=new Font("Segoe UI",15,FontStyle.Bold);
        more.Click+=(s,e)=>ProfileMenu(p,more);
        tile.Controls.Add(more);
        tile.KeyDown+=(s,e)=>{if(e.KeyCode==Keys.Apps||(e.Shift&&e.KeyCode==Keys.F10)){ProfileMenu(p,more);e.Handled=true;}};
    }
    tile.KeyDown+=(s,e)=>{
        int n=cards.Controls.IndexOf(tile),cols=Math.Max(1,(cards.ClientSize.Width-cards.Padding.Horizontal)/D(176));
        switch(e.KeyCode){case Keys.Left:n--;break;case Keys.Right:n++;break;case Keys.Up:n-=cols;break;case Keys.Down:n+=cols;break;default:return;}
        if(n>=0&&n<cards.Controls.Count)cards.Controls[n].Focus();e.Handled=true;
    };
    cards.Controls.Add(tile);
 }
 void AlignCards(){
    if(cards==null||cards.IsDisposed)return;
    int w=cards.ClientSize.Width;
    int cols=Math.Min(Math.Max(1,w/D(176)),Math.Max(cards.Controls.Count,1));
    int left=Math.Max(0,(w-cols*D(176))/2);
    if(cards.Padding.Left!=left)cards.Padding=new Padding(left,0,0,0);
 }
 void RefreshCards(){
    cards.SuspendLayout();
    try{
        while(cards.Controls.Count>0)cards.Controls[0].Dispose();
        foreach(var p in state.profiles)
            if(p.name.IndexOf(filter.Text.Trim(),StringComparison.CurrentCultureIgnoreCase)>=0)Card(p);
        Card(null);
        AlignCards();
    }finally{cards.ResumeLayout();}
 }
 void Trash(){
    using(var f=Dialog("Papelera de Aero",400,320)){
        var list=new FlowLayoutPanel{Dock=DockStyle.Fill,AutoScroll=true,Padding=new Padding(15)};
        f.Controls.Add(list);
        var trash=PathIn(root,"Papelera");
        if(Directory.Exists(trash))foreach(var path in Directory.GetDirectories(trash)){
            string id=Path.GetFileName(path);if(!Regex.IsMatch(id,"^[0-9a-f]{32}$"))continue;
            var file=PathIn(PathIn(trash,id),"profile.json");if(!File.Exists(file))continue;
            var person=json.Deserialize<Profile>(File.ReadAllText(file));
            list.Controls.Add(ActionButton("Restaurar "+person.name,0,0,330,()=>{Restore(id);filter.Clear();RefreshCards();f.Close();}));
        }
        if(list.Controls.Count==0)list.Controls.Add(Caption("La papelera está vacía",0,0,340,90));
        Fit(f);f.ShowDialog();
    }
 }
 Picker(){
    AutoScaleMode=AutoScaleMode.None;Text="Aero · "+channel+" · Perfiles";
    Icon=System.Drawing.Icon.ExtractAssociatedIcon(Application.ExecutablePath);
    Font=new Font("Segoe UI",10);ClientSize=new Size(842,604);StartPosition=FormStartPosition.CenterScreen;KeyPreview=true;
    var full=AnchorStyles.Top|AnchorStyles.Left|AnchorStyles.Right;
    var brand=Caption("A E R O   /   "+channel.ToUpperInvariant(),0,18,842,28,10,true);brand.ForeColor=Accent;brand.Anchor=full;
    var head=Caption("¿Quién está usando Aero?",0,48,842,55,21,true);head.Anchor=full;
    filter.Anchor=AnchorStyles.Top;filter.SetBounds(315,112,250,28);
    var search=Caption("Buscar",245,110,66,32);search.Anchor=AnchorStyles.Top;
    cards=new FlowLayoutPanel{Bounds=new Rectangle(16,158,810,356),AutoScroll=true,WrapContents=true,Anchor=full|AnchorStyles.Bottom};
    show=new CheckBox{Text="Mostrar al iniciar",Checked=state.picker,AutoSize=true,Left=666,Top=554,Anchor=AnchorStyles.Right|AnchorStyles.Bottom};
    show.CheckedChanged+=(s,e)=>Safe(()=>{state.picker=show.Checked;Save();});
    var guest=ActionButton("Modo invitado",24,544,154,()=>{Start(null,"guest");Close();});
    var tools=ActionButton("Más opciones",190,544,145,()=>{});
    guest.Anchor=tools.Anchor=AnchorStyles.Bottom|AnchorStyles.Left;
    tools.Click+=(s,e)=>{
        var menu=new ContextMenuStrip{BackColor=Surface,ForeColor=Ink};
        menu.Items.Add("Restaurar copia",null,(a,b)=>Safe(Recover));
        menu.Items.Add("Papelera de perfiles",null,(a,b)=>Safe(Trash));
        menu.Closed+=(a,b)=>menu.Dispose();menu.Show(tools,0,tools.Height);
    };
    Controls.AddRange(new Control[]{cards,filter,guest,tools,show,brand,head,search});
    Fit(this);
    var screen=Screen.FromPoint(Cursor.Position).WorkingArea;
    MinimumSize=new Size(Math.Min(D(568),screen.Width),Math.Min(D(450),screen.Height));
    Size=new Size(Math.Min(Width,screen.Width),Math.Min(Height,screen.Height));
    cards.ClientSizeChanged+=(s,e)=>AlignCards();
    filter.TextChanged+=(s,e)=>Safe(RefreshCards);
    KeyDown+=(s,e)=>{
        if(e.Control&&e.KeyCode==Keys.F){filter.Focus();e.SuppressKeyPress=true;}
        if(e.KeyCode==Keys.Escape){if(filter.Text.Length>0)filter.Clear();else Close();e.SuppressKeyPress=true;}
        if(e.KeyCode==Keys.Enter&&filter.Focused){((Tile)cards.Controls[0]).PerformClick();e.SuppressKeyPress=true;}
    };
    RefreshCards();
    Shown+=(s,e)=>{AlignCards();cards.Controls[0].Focus();};
 }
 static void Quick(Profile p){
    using(var menu=Dialog("Tú y Aero",340,550)){
        menu.FormBorderStyle=FormBorderStyle.FixedToolWindow;menu.ShowInTaskbar=false;menu.StartPosition=FormStartPosition.Manual;
        var pos=Cursor.Position;var work=Screen.FromPoint(pos).WorkingArea;
        var flow=new FlowLayoutPanel{Dock=DockStyle.Fill,AutoScroll=true,Padding=new Padding(12),FlowDirection=FlowDirection.TopDown,WrapContents=false};
        menu.Controls.Add(flow);
        var face=new Panel{Width=288,Height=68};face.Paint+=(s,e)=>DrawFace(e.Graphics,new Rectangle((face.Width-D(60))/2,D(4),D(60),D(60)),p);
        flow.Controls.Add(face);flow.Controls.Add(Caption(p.name,0,0,288,30,13,true));flow.Controls.Add(Caption(Account(p),0,0,288,26));
        Action next=null;
        Action<string,Profile,Action> row=(title,person,action)=>{
            var item=ActionButton(title,0,0,292,()=>{next=action;menu.Close();});
            if(person!=null){item.Person=person;item.Plain=false;item.Compact=true;}
            flow.Controls.Add(item);
        };
        row("Personalizar perfil",null,()=>{using(var f=new Picker())f.Edit(p);});
        if(channel=="Dev")row("Buscar actualizaciones",null,()=>UpdateDev("--manual"));
        row("Administrar cuenta",null,()=>Manage(p));
        flow.Controls.Add(new Panel{Width=292,Height=1,BackColor=Line});
        flow.Controls.Add(Caption("Otros perfiles",0,0,292,27,10,true));
        foreach(var q in state.profiles.Where(x=>x.id!=p.id))row(q.name,q,()=>Start(q,"normal"));
        row("+  Añadir perfil",null,()=>{using(var f=new Picker())f.NewProfile();});
        row("Abrir perfil de invitado",null,()=>Start(null,"guest"));
        row("Administrar perfiles",null,()=>{
            var open=Application.OpenForms.OfType<Picker>().FirstOrDefault(x=>x.Visible);
            if(open!=null){open.RefreshCards();open.Activate();}
            else using(var f=new Picker())f.ShowDialog();
        });
        row("Abrir incógnito",null,()=>Start(p,"incognito"));
        Fit(menu);menu.Height=Math.Min(work.Height,menu.Height);menu.Location=new Point(Math.Max(work.Left,Math.Min(work.Right-menu.Width,pos.X-menu.Width+D(30))),Math.Max(work.Top,Math.Min(work.Bottom-menu.Height,pos.Y+D(12))));
        menu.Deactivate+=(s,e)=>menu.Close();menu.KeyPreview=true;
        menu.KeyDown+=(s,e)=>{if(e.KeyCode==Keys.Escape)menu.Close();};menu.ShowDialog();if(next!=null)next();
    }
 }
}
