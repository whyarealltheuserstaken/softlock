using System;
using System.IO;
using System.Windows.Forms;
using Microsoft.Web.WebView2.Core;
using Microsoft.Web.WebView2.WinForms;
class Visual {
 [STAThread] static void Main(string[] args) {
  Application.EnableVisualStyles();
  string dir=AppDomain.CurrentDomain.BaseDirectory;
  bool test=args.Length>0 && args[0]=="--capture";
  var f=new Form{Text="SoftLock unqualified rehearsal   |   Offline visual review only   |   No service or protection", Width=1090,Height=806};
  var w=new WebView2{Dock=DockStyle.Fill};
  f.Controls.Add(w);
  f.Shown+=async delegate {
   try{
    var env=await CoreWebView2Environment.CreateAsync(null,Path.Combine(Path.GetTempPath(),"SLClosure-Visual-"+Guid.NewGuid()));
    await w.EnsureCoreWebView2Async(env);
    var c=w.CoreWebView2;
    c.Settings.AreHostObjectsAllowed=false;
    c.Settings.IsWebMessageEnabled=false;
    c.Settings.AreDevToolsEnabled=false;
    c.Settings.AreDefaultContextMenusEnabled=false;
    c.NewWindowRequested+=(o,e)=>e.Handled=true;
    c.PermissionRequested+=(o,e)=>e.State=CoreWebView2PermissionState.Deny;
    c.SetVirtualHostNameToFolderMapping("review.invalid",Path.Combine(dir,"dist"),CoreWebView2HostResourceAccessKind.DenyCors);
    c.AddWebResourceRequestedFilter("*",CoreWebView2WebResourceContext.All);
    c.WebResourceRequested+=(o,e)=>{if(!e.Request.Uri.StartsWith("https://review.invalid/"))e.Response=env.CreateWebResourceResponse(null,403,"Forbidden","");};
    c.NavigationStarting+=(o,e)=>{if(!e.Uri.StartsWith("https://review.invalid/"))e.Cancel=true;};
    c.Navigate("https://review.invalid/index.html");
    if(test){
     await System.Threading.Tasks.Task.Delay(2800);
     File.WriteAllText(Path.Combine(dir,"result.txt"),env.BrowserVersionString+"\n");
     foreach(string route in new[]{"Status","Lock screen","Unlock methods","Keep awake & online","Pause apps","Hardening","Updates","About service"}){
      await c.ExecuteScriptAsync("Array.from(document.querySelectorAll('aside button')).find(b=>b.innerText.trim()==='"+route+"').click()");
      await System.Threading.Tasks.Task.Delay(450);
      File.AppendAllText(Path.Combine(dir,"result.txt"),await c.ExecuteScriptAsync("document.body.innerText.slice(0,380)")+"\n");
      using(var stream=File.Create(Path.Combine(dir,route+".png"))) await c.CapturePreviewAsync(CoreWebView2CapturePreviewImageFormat.Png,stream);
     }
     f.Close();
    }
   }catch(Exception ex){File.WriteAllText(Path.Combine(dir,"error.txt"),ex.ToString());f.Close();}
  };
  Application.Run(f);
 }
}
