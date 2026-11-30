using System;
using System.Collections.Generic;
using System.Configuration;
using System.IO;
using System.Linq;
using System.Net;
using System.Reflection;
using System.Security.Claims;
using System.Security.Cryptography;
using System.Text;
using System.Threading.Tasks;
using Bussiness;
using Bussiness.Managers;
using log4net;
using Microsoft.AspNetCore.Authentication;
using Microsoft.AspNetCore.Authentication.Cookies;
using Microsoft.AspNetCore.Builder;
using Microsoft.AspNetCore.Hosting;
using Microsoft.AspNetCore.Http;
using Microsoft.Extensions.DependencyInjection;
using Microsoft.Extensions.Logging;
using Newtonsoft.Json;
using Newtonsoft.Json.Linq;
using Tank.Web;

namespace GameAdmin.Web
{
    public static class Program
    {
        private static readonly ILog log = LogManager.GetLogger(MethodBase.GetCurrentMethod().DeclaringType);

        private static readonly Dictionary<string, MethodInfo> PageMethods = typeof(AdminMethods)
            .GetMethods(BindingFlags.Public | BindingFlags.Static)
            .ToDictionary(m => m.Name, StringComparer.OrdinalIgnoreCase);

        public static void Main(string[] args)
        {
            log4net.Config.XmlConfigurator.Configure(LogManager.GetRepository(Assembly.GetEntryAssembly()),
                new FileInfo(Path.Combine(AppContext.BaseDirectory, "logconfig.xml")));
            string root = ResolvePath(ConfigurationManager.AppSettings["Admin.Root"] ?? "../../../../GameAdmin");
            string urls = ConfigurationManager.AppSettings["Admin.Urls"] ?? "http://127.0.0.1:8081";
            string password = ConfigurationManager.AppSettings["Admin.Password"] ?? "";
            log.InfoFormat("Site root: {0}", root);
            if (password.Length == 0)
            {
                log.Error("Admin.Password is not set (appSettings.local.config, see deploy/configure-local.sh): every login is refused");
            }

            if (!LanguageMgr.Setup(AppContext.BaseDirectory))
            {
                log.Error("LanguageMgr setup failed (check LanguagePath)");
            }
            // Item templates are needed to send items; load them now instead of on the first mail.
            Task.Run(() => log.Info(ItemMgr.Init() ? "Item templates loaded" : "Loading item templates failed"));

            WebApplicationBuilder builder = WebApplication.CreateBuilder(new WebApplicationOptions
            {
                Args = args,
                ContentRootPath = AppContext.BaseDirectory
            });
            builder.Logging.ClearProviders();
            builder.WebHost.UseUrls(urls.Split(';', StringSplitOptions.RemoveEmptyEntries));
            builder.Services.AddAuthentication(CookieAuthenticationDefaults.AuthenticationScheme)
                .AddCookie(options =>
                {
                    options.Cookie.Name = "GameAdmin";
                    options.Cookie.HttpOnly = true;
                    // Strict: other sites cannot make the browser call the page methods with this cookie.
                    options.Cookie.SameSite = SameSiteMode.Strict;
                    options.LoginPath = "/login";
                    options.ExpireTimeSpan = TimeSpan.FromHours(12);
                    // The page methods are called by jQuery: answer 401 there instead of the login page.
                    options.Events.OnRedirectToLogin = context =>
                    {
                        if (context.Request.Path.Value.Contains("/mainRequest.ashx/", StringComparison.OrdinalIgnoreCase))
                        {
                            context.Response.StatusCode = StatusCodes.Status401Unauthorized;
                        }
                        else
                        {
                            context.Response.Redirect(context.RedirectUri);
                        }
                        return Task.CompletedTask;
                    };
                });
            builder.Services.AddAuthorization();

            WebApplication app = builder.Build();
            app.UseAuthentication();
            app.UseAuthorization();

            app.MapGet("/login", (HttpContext context) => Results.Content(LoginPage(context.Request.Query["ReturnUrl"], false), "text/html; charset=utf-8"));
            app.MapPost("/login", async (HttpContext context) =>
            {
                IFormCollection form = await context.Request.ReadFormAsync();
                string returnUrl = form["ReturnUrl"];
                if (!CheckPassword(form["password"], password))
                {
                    log.WarnFormat("Failed login from {0}", context.Connection.RemoteIpAddress);
                    await Task.Delay(1000);
                    return Results.Content(LoginPage(returnUrl, true), "text/html; charset=utf-8");
                }
                ClaimsIdentity identity = new ClaimsIdentity(new[] { new Claim(ClaimTypes.Name, "admin") }, CookieAuthenticationDefaults.AuthenticationScheme);
                await context.SignInAsync(CookieAuthenticationDefaults.AuthenticationScheme, new ClaimsPrincipal(identity));
                return Results.Redirect(IsLocalUrl(returnUrl) ? returnUrl : "/Admin/sendMail5Item.aspx");
            });
            app.MapGet("/logout", async (HttpContext context) =>
            {
                await context.SignOutAsync(CookieAuthenticationDefaults.AuthenticationScheme);
                return Results.Redirect("/login");
            });

            WebFormsLite renderer = new WebFormsLite(root);
            ItemPages pages = new ItemPages(root);
            MapPage(app, renderer, new[] { "/", "/Default.aspx" }, "Default.aspx", (query, labels) => "");
            MapPage(app, renderer, new[] { "/Admin/sendMail5Item.aspx" }, "Admin/sendMail5Item.aspx", (query, labels) =>
            {
                pages.SendMail5Item(labels);
                return "";
            });
            MapPage(app, renderer, new[] { "/Admin/serverConfig.aspx" }, "Admin/serverConfig.aspx", (query, labels) => "");
            MapPage(app, renderer, new[] { "/Admin/notice.aspx" }, "Admin/notice.aspx", (query, labels) => "");
            MapPage(app, renderer, new[] { "/Admin/popup.aspx" }, "Admin/popup.aspx", (query, labels) => pages.Popup(query["IDs"], query["keys"], labels));
            MapPage(app, renderer, new[] { "/Admin/popupInfo.aspx" }, "Admin/popupInfo.aspx", (query, labels) => pages.PopupInfo(query["IDs"], query["keys"], labels));
            MapPage(app, renderer, new[] { "/Admin/customItem.aspx" }, "Admin/customItem.aspx", (query, labels) => pages.CustomItem(query["IDs"], query["keys"], labels));
            app.MapPost("/Admin/mainRequest.ashx/{method}", CallPageMethod).RequireAuthorization();
            app.MapPost("/mainRequest.ashx/{method}", CallPageMethod).RequireAuthorization();

            foreach (string folder in new[] { "Images", "Scripts", "Styles" })
            {
                app.UseStaticFiles(new StaticFileOptions
                {
                    FileProvider = new CaseInsensitiveFileProvider(Path.Combine(root, folder)),
                    RequestPath = "/" + folder
                });
            }

            app.Lifetime.ApplicationStarted.Register(() => log.InfoFormat("GameAdmin listening on {0}", urls));
            app.Run();
        }

        private delegate string PageCodeBehind(IQueryCollection query, Dictionary<string, string> labels);

        private static void MapPage(WebApplication app, WebFormsLite renderer, string[] routes, string page, PageCodeBehind codeBehind)
        {
            foreach (string route in routes)
            {
                app.MapGet(route, (HttpContext context) =>
                {
                    Dictionary<string, string> labels = new Dictionary<string, string>(StringComparer.OrdinalIgnoreCase);
                    string written = codeBehind(context.Request.Query, labels);
                    return Results.Content(written + renderer.Render(page, labels), "text/html; charset=utf-8");
                }).RequireAuthorization();
            }
        }

        /// <summary>
        /// ASP.NET AJAX page method call: the body is a JSON object of arguments (the pages build it by hand,
        /// with unquoted names and single-quoted strings, which Newtonsoft accepts) and the answer is {"d": result}.
        /// </summary>
        private static async Task<IResult> CallPageMethod(HttpContext context, string method)
        {
            if (!PageMethods.TryGetValue(method, out MethodInfo target))
            {
                return Error(404, "Unknown web method " + method + ".");
            }
            string body;
            using (StreamReader reader = new StreamReader(context.Request.Body, Encoding.UTF8))
            {
                body = await reader.ReadToEndAsync();
            }
            JObject args;
            try
            {
                args = string.IsNullOrWhiteSpace(body) ? new JObject() : JObject.Parse(body);
            }
            catch (JsonException e)
            {
                return Error(500, "Invalid JSON primitive: " + e.Message);
            }
            ParameterInfo[] parameters = target.GetParameters();
            object[] values = new object[parameters.Length];
            for (int i = 0; i < parameters.Length; i++)
            {
                JToken token = args.GetValue(parameters[i].Name, StringComparison.OrdinalIgnoreCase);
                if (token == null)
                {
                    return Error(500, "Invalid web service call, missing value for parameter: '" + parameters[i].Name + "'.");
                }
                try
                {
                    values[i] = token.ToObject(parameters[i].ParameterType);
                }
                catch (Exception e) when (e is FormatException || e is ArgumentException || e is JsonException || e is OverflowException)
                {
                    return Error(500, "Cannot convert " + token + " to " + parameters[i].ParameterType.Name + ".");
                }
            }
            try
            {
                object result = await Task.Run(() => target.Invoke(null, values));
                return Results.Content(JsonConvert.SerializeObject(new { d = result }), "application/json; charset=utf-8");
            }
            catch (TargetInvocationException e)
            {
                log.Error("Page method " + method, e.InnerException);
                return Error(500, e.InnerException?.Message ?? e.Message);
            }
        }

        private static IResult Error(int status, string message)
        {
            return Results.Content(JsonConvert.SerializeObject(new { Message = message }), "application/json; charset=utf-8", Encoding.UTF8, status);
        }

        private static bool CheckPassword(string given, string expected)
        {
            if (string.IsNullOrEmpty(expected) || given == null)
            {
                return false;
            }
            byte[] a = SHA256.HashData(Encoding.UTF8.GetBytes(given));
            byte[] b = SHA256.HashData(Encoding.UTF8.GetBytes(expected));
            return CryptographicOperations.FixedTimeEquals(a, b);
        }

        private static bool IsLocalUrl(string url)
        {
            return !string.IsNullOrEmpty(url) && url.StartsWith('/') && !url.StartsWith("//") && !url.StartsWith("/\\");
        }

        private static string LoginPage(string returnUrl, bool failed)
        {
            return "<!DOCTYPE html><html lang=\"vi\"><head><meta charset=\"utf-8\">"
                + "<meta name=\"viewport\" content=\"width=device-width, initial-scale=1.0\">"
                + "<title>Tank Manager — Đăng nhập Quản trị</title>"
                + "<link rel=\"preconnect\" href=\"https://fonts.googleapis.com\">"
                + "<link rel=\"preconnect\" href=\"https://fonts.gstatic.com\" crossorigin>"
                + "<link href=\"https://fonts.googleapis.com/css2?family=Be+Vietnam+Pro:wght@400;500;600;700;800&display=swap\" rel=\"stylesheet\">"
                + "<style>"
                + "*{box-sizing:border-box;margin:0;padding:0}"
                + "html,body{min-height:100vh;font-family:'Be Vietnam Pro','Segoe UI',system-ui,sans-serif;color:#f8fafc;background:#070b14;display:flex;align-items:center;justify-content:center;padding:24px;overflow:hidden}"
                + ".bg{position:fixed;inset:0;z-index:0;background:radial-gradient(circle at 18% 20%,rgba(251,191,36,.22),transparent 42%),radial-gradient(circle at 82% 24%,rgba(56,189,248,.18),transparent 42%),radial-gradient(circle at 50% 88%,rgba(16,185,129,.18),transparent 48%),linear-gradient(155deg,#070b14 0%,#0f172a 55%,#090f1d 100%)}"
                + ".card{position:relative;z-index:1;width:100%;max-width:410px;padding:34px 30px 28px;border-radius:24px;background:rgba(15,23,42,.78);backdrop-filter:blur(22px);-webkit-backdrop-filter:blur(22px);border:1px solid rgba(251,191,36,.3);box-shadow:0 24px 70px rgba(0,0,0,.62),0 0 40px rgba(251,191,36,.1),inset 0 1px 0 rgba(255,255,255,.12);animation:in .5s ease-out both}"
                + "@keyframes in{from{opacity:0;transform:translateY(16px) scale(.98)}to{opacity:1;transform:none}}"
                + ".logo{width:64px;height:64px;margin:0 auto 14px;border-radius:18px;background:linear-gradient(135deg,rgba(251,191,36,.2),rgba(16,185,129,.16));border:1px solid rgba(251,191,36,.42);display:flex;align-items:center;justify-content:center;box-shadow:0 10px 26px rgba(251,191,36,.18)}"
                + ".logo img{width:46px;height:46px;object-fit:contain}"
                + "h1{text-align:center;font-size:22px;font-weight:800;background:linear-gradient(90deg,#fff 0%,#fde68a 100%);-webkit-background-clip:text;-webkit-text-fill-color:transparent;margin-bottom:5px}"
                + ".sub{text-align:center;font-size:13px;color:#94a3b8;margin-bottom:22px}"
                + ".err{display:flex;align-items:center;gap:8px;padding:10px 14px;border-radius:12px;margin-bottom:16px;background:rgba(244,63,94,.16);border:1px solid rgba(251,113,133,.45);color:#fecdd3;font-size:13.5px;font-weight:600}"
                + "label{display:block;font-size:12.5px;font-weight:600;color:#e2e8f0;margin-bottom:7px}"
                + ".inp-wrap{position:relative;display:flex;align-items:center;margin-bottom:16px}"
                + ".inp-wrap input{width:100%;height:46px;padding:0 44px 0 42px;border-radius:12px;border:1px solid rgba(148,163,184,.28);background:rgba(2,6,23,.62);color:#fff;font-family:inherit;font-size:14.5px;outline:none;transition:all .2s}"
                + ".inp-wrap input:focus{border-color:#fbbf24;box-shadow:0 0 0 3px rgba(251,191,36,.18)}"
                + ".ic{position:absolute;left:14px;width:18px;height:18px;color:#94a3b8;pointer-events:none}"
                + ".inp-wrap:focus-within .ic{color:#fbbf24}"
                + ".eye{position:absolute;right:10px;width:32px;height:32px;border:none;border-radius:8px;background:transparent;color:#94a3b8;cursor:pointer;display:flex;align-items:center;justify-content:center}"
                + ".eye:hover{color:#fff;background:rgba(255,255,255,.08)}"
                + ".btn{width:100%;height:46px;border:none;border-radius:12px;font-family:inherit;font-size:15px;font-weight:800;color:#1c1000;cursor:pointer;background:linear-gradient(135deg,#fef08a 0%,#fbbf24 50%,#f59e0b 100%);box-shadow:0 10px 26px rgba(245,158,11,.4),inset 0 1px 0 rgba(255,255,255,.55);transition:all .2s}"
                + ".btn:hover{transform:translateY(-2px);filter:brightness(1.06);box-shadow:0 14px 30px rgba(245,158,11,.5)}"
                + ".foot{margin-top:18px;text-align:center;font-size:12px;color:#64748b}"
                + "</style></head><body><div class=\"bg\"></div>"
                + "<div class=\"card\">"
                + "<div class=\"logo\"><img src=\"/Images/ga.png\" alt=\"Tank Manager\" onerror=\"this.style.display='none'\"></div>"
                + "<h1>Tank Manager</h1>"
                + "<p class=\"sub\">Cổng quản trị máy chủ DDTank 4.1</p>"
                + (failed ? "<div class=\"err\">&#9888; Sai mật khẩu quản trị, vui lòng thử lại.</div>" : "")
                + "<form method=\"post\" action=\"/login\">"
                + "<input type=\"hidden\" name=\"ReturnUrl\" value=\"" + WebUtility.HtmlEncode(returnUrl ?? "") + "\" />"
                + "<label for=\"pw\">Mật khẩu quản trị</label>"
                + "<div class=\"inp-wrap\">"
                + "<input id=\"pw\" type=\"password\" name=\"password\" placeholder=\"Nhập Admin Password...\" autofocus required />"
                + "<svg class=\"ic\" viewBox=\"0 0 24 24\" fill=\"none\" stroke=\"currentColor\" stroke-width=\"2\"><rect x=\"3\" y=\"11\" width=\"18\" height=\"11\" rx=\"2\"/><path d=\"M7 11V7a5 5 0 0 1 10 0v4\"/></svg>"
                + "<button type=\"button\" class=\"eye\" onclick=\"var e=document.getElementById('pw');e.type=e.type==='password'?'text':'password';this.style.color=e.type==='text'?'#fbbf24':'#94a3b8'\" aria-label=\"Hiện mật khẩu\"><svg width=\"18\" height=\"18\" viewBox=\"0 0 24 24\" fill=\"none\" stroke=\"currentColor\" stroke-width=\"2\"><path d=\"M1 12s4-8 11-8 11 8 11 8-4 8-11 8-11-8-11-8z\"/><circle cx=\"12\" cy=\"12\" r=\"3\"/></svg></button>"
                + "</div>"
                + "<button type=\"submit\" class=\"btn\">Đăng nhập Quản trị</button>"
                + "</form>"
                + "<div class=\"foot\">DDTank 4.1 &middot; Protected Admin Portal</div>"
                + "</div></body></html>";
        }

        private static string ResolvePath(string path)
        {
            return Path.GetFullPath(Path.IsPathRooted(path) ? path : Path.Combine(AppContext.BaseDirectory, path));
        }
    }
}
