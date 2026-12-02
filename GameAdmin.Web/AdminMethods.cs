using System;
using System.Collections.Generic;
using System.Configuration;
using System.Linq;
using System.Net;
using System.Reflection;
using System.Text.RegularExpressions;
using Bussiness;
using Bussiness.CenterService;
using Bussiness.Managers;
using Bussiness.Protocol;
using Game.Base.Config;
using log4net;
using Newtonsoft.Json;
using SqlDataProvider.Data;

namespace GameAdmin.Web
{
    /// <summary>
    /// The page methods of GameAdmin/Admin/mainRequest.ashx.cs (jQuery POSTs to mainRequest.ashx/&lt;Method&gt;),
    /// ported to this repo's Bussiness API. Each public static method here can be called by name;
    /// they return HTML fragments that the pages insert as they are.
    /// Changes from the original:
    ///   - PlayerBussiness.SendMail(mail) and WorldEventMgr.SendItemsToMail(..., title, content) take no
    ///     server/agent ID here. SendMail also tells the center server, so online players get the mail.
    ///   - The receiver can be a user name, a nickname or a character ID for both SendMoney and SendMailByAdmin.
    ///   - Text typed into the page is HTML-encoded before it is echoed back.
    /// </summary>
    public static class AdminMethods
    {
        private static readonly ILog log = LogManager.GetLogger(MethodBase.GetCurrentMethod().DeclaringType);

        private static int Setting(string key, int fallback)
        {
            return int.TryParse(ConfigurationManager.AppSettings[key], out int value) ? value : fallback;
        }

        private static string Encode(string text)
        {
            return WebUtility.HtmlEncode(text ?? "");
        }

        /// <summary>The original "Thêm vào / Xoá / Chỉnh sửa" links: never implemented, they show the "not built yet" panel.</summary>
        public static string SelectFunc(int request, int requestID)
        {
            return request >= 1 && request <= 3 ? NotBuiltYet() : "";
        }

        public static string Search_Item(int GoodsID)
        {
            using ProduceBussiness business = new ProduceBussiness();
            ItemTemplateInfo item = business.GetSingleGoods(GoodsID);
            if (item == null)
            {
                return "Không tìm thấy Item có ID: " + GoodsID;
            }
            string disableReason = GetDisableReason(item);
            string html = "<table ><tr>"
                + ItemHtml.MidTable(item.Name, item.CategoryID, item.TemplateID, ItemHtml.IconUrl(item).ToLower(), item.Pic)
                + "</tr></table>";
            if (disableReason != null)
            {
                html += "<div style=\"margin-top:8px;padding:7px 10px;border-radius:9px;background:rgba(244,63,94,.16);border:1px solid rgba(251,113,133,.45);color:#fecdd3;font-size:12px;font-weight:700;\">&#9888; Item bị vô hiệu hóa khi gửi: "
                    + Encode(disableReason) + "</div>";
            }
            return html;
        }

        public static string SendMoney(string UserName, int Gold, int Money, int GiftToken)
        {
            using PlayerBussiness business = new PlayerBussiness();
            PlayerInfo player = FindPlayer(business, UserName);
            if (player == null)
            {
                return "Tài khoản <strong>" + Encode(UserName) + "</strong> không tồn tại.";
            }
            MailInfo mail = new MailInfo
            {
                Title = "Send Money, Gold, Gif Token",
                Content = "Bạn nhận được " + Money + " Xu, " + Gold + " Vàng, " + GiftToken + " Lễ kim",
                ReceiverID = player.ID,
                Receiver = player.NickName,
                Sender = "Administrators",
                SenderID = 0,
                Gold = Gold,
                Money = Money,
                GiftToken = GiftToken
            };
            if (!business.SendMail(mail))
            {
                return "Gửi thất bại!";
            }
            log.InfoFormat("SendMoney to {0} ({1}): {2} Xu, {3} Vàng, {4} Lễ kim", player.NickName, player.ID, Money, Gold, GiftToken);
            return "Đã chuyển thành công <br /> " + Money + " Xu <br /> " + Gold + " Vàng <br /> " + GiftToken
                + " Lễ kim <br /> cho tài khoản <strong>" + Encode(UserName) + "</strong>";
        }

        /// <param name="param">attached items, "TemplateID,Count,ValidDays,Strengthen,Attack,Defend,Agility,Luck,IsBind|..."</param>
        public static string SendMailByAdmin(string title, string content, string UserName, string param)
        {
            if (string.IsNullOrEmpty(content) || content.Length > 2000)
            {
                content = "You got Items from Administrators! How Luck!";
            }
            if (string.IsNullOrEmpty(title) || title.Length > 1000)
            {
                title = "Email from Administrators!";
            }
            try
            {
                using PlayerBussiness business = new PlayerBussiness();
                PlayerInfo player = FindPlayer(business, UserName);
                if (player == null)
                {
                    return "Bạn chưa tạo nhân vật.";
                }
                if (string.IsNullOrEmpty(param))
                {
                    MailInfo mail = new MailInfo
                    {
                        Title = title,
                        Content = content,
                        ReceiverID = player.ID,
                        Receiver = player.NickName,
                        Sender = "Administrators",
                        SenderID = 0
                    };
                    if (!business.SendMail(mail))
                    {
                        return "Gửi thất bại!";
                    }
                    log.InfoFormat("SendMail to {0} ({1}): {2}", player.NickName, player.ID, title);
                    return "Gởi thư cho Tài khoản(Nickname) <strong>" + Encode(UserName) + "</strong>, thành công!";
                }

                const int MaxStackableTotalCount = 99999;
                const int MaxStacksPerSlot = 100;
                const int MaxTotalStacksPerSend = 200;

                string result = "Gửi thất bại!";
                int maxCompose = Setting("MAX_COMPOSE", 50);
                int maxStrengthen = Setting("MAX_STRENGTGTHEN", 15);
                List<ItemInfo> items = new List<ItemInfo>();
                List<string> blockedItems = new List<string>();
                foreach (string itemStr in param.Split('|'))
                {
                    string[] f = itemStr.Split(',');
                    if (f.Length < 9 || f[0] == "")
                    {
                        continue;
                    }
                    int templateId = int.Parse(f[0]);
                    ItemTemplateInfo template = ItemMgr.FindItemTemplate(templateId);
                    if (template == null)
                    {
                        blockedItems.Add("#" + templateId + " (không tồn tại trong DB)");
                        continue;
                    }
                    string disableReason = GetDisableReason(template);
                    if (disableReason != null)
                    {
                        blockedItems.Add("#" + templateId + " " + (template.Name ?? "") + " (" + disableReason + ")");
                        continue;
                    }

                    int requestedCount = Math.Max(1, int.Parse(f[1]));
                    int validDate = int.Parse(f[2]);
                    int strengthen = Math.Min(int.Parse(f[3]), maxStrengthen);
                    int atk = Math.Min(int.Parse(f[4]), maxCompose);
                    int def = Math.Min(int.Parse(f[5]), maxCompose);
                    int agi = Math.Min(int.Parse(f[6]), maxCompose);
                    int luck = Math.Min(int.Parse(f[7]), maxCompose);
                    bool isBind = Convert.ToBoolean(f[8]);

                    int perStackMax = Math.Max(1, template.MaxCount);
                    int allowedMax = perStackMax == 1
                        ? 20
                        : Math.Min(MaxStackableTotalCount, perStackMax * MaxStacksPerSlot);
                    if (requestedCount > allowedMax)
                    {
                        blockedItems.Add("#" + templateId + " " + (template.Name ?? "")
                            + " (số lượng " + requestedCount + " vượt giới hạn tối đa " + allowedMax + ")");
                        continue;
                    }

                    int remaining = requestedCount;
                    while (remaining > 0)
                    {
                        int chunk = Math.Min(remaining, perStackMax);
                        ItemInfo item = ItemInfo.CreateFromTemplate(template, 1, 105);
                        item.Count = chunk;
                        item.ValidDate = validDate;
                        item.StrengthenLevel = strengthen;
                        item.AttackCompose = atk;
                        item.DefendCompose = def;
                        item.AgilityCompose = agi;
                        item.LuckCompose = luck;
                        item.IsBinds = isBind;
                        items.Add(item);
                        remaining -= chunk;
                    }
                }
                if (blockedItems.Count > 0)
                {
                    return "Không thể gửi vì có vật phẩm bị vô hiệu hóa / vượt giới hạn:<br />"
                        + string.Join("<br />", blockedItems.Select(Encode));
                }
                if (items.Count > MaxTotalStacksPerSend)
                {
                    return "Tổng số ô vật phẩm sau khi tách (" + items.Count + " ô) vượt giới hạn tối đa "
                        + MaxTotalStacksPerSend + " ô / lần gửi (tương đương " + (MaxTotalStacksPerSend / 5) + " thư). Hãy chia bớt ra gửi làm nhiều lần.";
                }
                if (items.Count > 0)
                {
                    bool sent = WorldEventMgr.SendItemsToMail(items, player.ID, player.NickName, title, content);
                    if (!sent)
                    {
                        log.ErrorFormat("SendMail FAILED for {0} ({1}): {2}", player.NickName, player.ID, param);
                        return "Gửi thư thất bại (lỗi lưu DB — vui lòng kiểm tra admin.log)!";
                    }
                    int mailCount = (items.Count + 4) / 5;
                    log.InfoFormat("SendMail with {0} stacks ({1} mails) to {2} ({3}): {4}", items.Count, mailCount, player.NickName, player.ID, param);
                    result = "Đã gửi thành công <strong>" + mailCount + " thư</strong> (" + items.Count
                        + " ô vật phẩm) cho <strong>" + Encode(player.NickName) + "</strong>!";
                }
                return result;
            }
            catch (Exception e)
            {
                log.Error("SendMailByAdmin", e);
                return Encode(e.ToString());
            }
        }

        public const int TopNotchCategoryID = -1;

        private static readonly HashSet<int> CorePropP10Ids = new HashSet<int>
        {
            11560, // Châu báu chúc phúc công kích
            11561, // Châu báu chúc phúc phòng ngự
            11562, // Châu báu chúc phúc thuộc tính
            11569, // Thẻ Biến Tính
            11570, // Phiếu tạo mới thú cưng
            11576, // Chúc phúc cổ xưa
            201567 // Đá Manh Hóa
        };

        private static readonly int[] TopNotchUpgradeIds =
        {
            11035, 11036, 11026, 11027, 11034, // Mũi khoan cấp 1..5
            11024, 11025,                       // Đá cường hóa 5, 6
            11028, 11020,                       // Bùa may mắn 100%, Bùa ma thuật
            11030, 11031, 11032, 11033,         // Đá hợp thành 5 (Chu Tước, Huyền Vũ, Thanh Long, Bạch Hổ)
            11150, 11154,                       // Đá tăng bậc, Đá tăng cấp Lv3
            11185, 11188,                       // Bùa Tăng Sao, Đá Tăng Sao Lv3
            11560, 11561, 11562,                // Châu báu chúc phúc Công/Thủ/Thuộc tính
            11689, 100100, 11160, 201567,       // Nguồn sức mạnh, Chiến hồn đơn, Đá tím, Đá Manh Hóa
            12207, 11905, 11992, 11100,         // Hồ Lô-Truyền Thuyết, Nước KN 5, Thẻ VIP, Loa lớn thế giới
            334103                              // Thức Ăn (Cao)
        };

        private static readonly Regex FragmentNameRegex = new Regex(
            @"mảnh|manh|fragment|công thức|cong thuc",
            RegexOptions.IgnoreCase | RegexOptions.Compiled);

        private static readonly Regex EventBoxRegex = new Regex(
            @"giáng sinh|noel|natal|trung thu|tết|\btet\b|lì xì|li xi|halloween|bí ngô|bí đỏ|valentine|tình yêu|phục sinh|quốc khánh|thần tài|closeup|gà vàng|gà hành|sinh nhật|thiếu nhi|tân xuân|cây xanh|ném tuyết|tuần lộc|sự kiện|event|hoạt động|đổi thưởng|nhiệm vụ",
            RegexOptions.IgnoreCase | RegexOptions.Compiled);

        private static readonly Regex LowerStarPetRegex = new Regex(
            @"(\b[1-4]\s*sao\b|\s+[1-4]$)",
            RegexOptions.IgnoreCase | RegexOptions.Compiled);

        public static string Load_ItemIcon(int CategoryID, int page_number, bool show_smartpaginator)
        {
            return Load_ItemIcon_Filtered(CategoryID, page_number, show_smartpaginator, "all", "");
        }

        public static string Load_ItemIcon_Filtered(int CategoryID, int page_number, bool show_smartpaginator, string filter, string keyword)
        {
            string normFilter = string.IsNullOrWhiteSpace(filter) ? "all" : filter.Trim().ToLowerInvariant();
            string normKeyword = (keyword ?? "").Trim();

            ItemTemplateInfo[] items;
            string heading;

            if (CategoryID == TopNotchCategoryID)
            {
                items = GetTopNotchItems(normFilter);
                heading = "★ Top-Notch — " + TopNotchFilterLabel(normFilter);
            }
            else
            {
                using ProduceBussiness business = new ProduceBussiness();
                items = business.GetSingleCategory(CategoryID);

                if (CategoryID == 11 && normFilter != "all")
                {
                    items = items.Where(it => IsDisplayable(it) && MatchesPropFilter(it, normFilter)).ToArray();
                    heading = "Đạo cụ hỗ trợ — " + PropFilterLabel(normFilter);
                }
                else
                {
                    heading = "List Item";
                }
            }

            if (normKeyword.Length > 0)
            {
                items = items.Where(it =>
                    (it.Name != null && it.Name.IndexOf(normKeyword, StringComparison.OrdinalIgnoreCase) >= 0)
                    || it.TemplateID.ToString().IndexOf(normKeyword, StringComparison.OrdinalIgnoreCase) >= 0).ToArray();
            }

            int disabledCount = items.Count(it => GetDisableReason(it) != null);
            string disabledSuffix = disabledCount > 0
                ? " <small style=\"font-size:11.5px;font-weight:700;color:#fda4af;\">&middot; " + disabledCount + " item lỗi DB đã tắt</small>"
                : "";
            string countSuffix = " <small style=\"font-size:12px;font-weight:600;color:#94a3b8;\">(" + items.Length + " vật phẩm)</small>" + disabledSuffix;
            string gridHtml = items.Length > 0
                ? "<table>" + IconGrid(items, page_number, 16, 4, item => item.TemplateID + ", " + item.MaxCount) + "</table>"
                : "<div style=\"padding:64px 16px;text-align:center;color:#94a3b8;font-size:13.5px;\">Không tìm thấy vật phẩm phù hợp với bộ lọc hiện tại.</div>";

            string html = "<div style=\"font-size: 18px; font-weight: bold; color: #003366; margin: 3px 3px 3px 3px; height: 25px;\">"
                + Encode(heading) + countSuffix
                + "</div><div style=\"min-height: 407px; width: 100%\">"
                + gridHtml
                + "</div><span style=\"font-size:12px; color:#FF0000\">Tips: Click vào Items bạn cần, chương trình sẽ tự động thêm Item vào ô đính kèm.</span>";

            if (show_smartpaginator && items.Length > 0)
            {
                string filterJs = JsonConvert.SerializeObject(normFilter);
                string keywordJs = JsonConvert.SerializeObject(normKeyword);
                html += Paginator(items.Length, 4, 16,
                    "loading_ItemIcon_Filtered(" + CategoryID + ", newPage, false, " + filterJs + ", " + keywordJs + ");");
            }
            return html;
        }

        private sealed class ItemIntegritySnapshot
        {
            public HashSet<int> AllTemplateIds { get; init; } = new HashSet<int>();
            public HashSet<int> ValidWeaponIds { get; init; } = new HashSet<int>();
            public HashSet<int> ValidBoxIds { get; init; } = new HashSet<int>();
            public HashSet<int> ValidPetTemplateIds { get; init; } = new HashSet<int>();
            public HashSet<int> ValidCardIds { get; init; } = new HashSet<int>();
        }

        private static readonly object IntegrityLock = new object();
        private static volatile ItemIntegritySnapshot _integrity;

        private static ItemIntegritySnapshot GetIntegrity()
        {
            ItemIntegritySnapshot snap = _integrity;
            if (snap != null)
            {
                return snap;
            }
            lock (IntegrityLock)
            {
                if (_integrity != null)
                {
                    return _integrity;
                }
                HashSet<int> allIds = new HashSet<int>();
                HashSet<int> cardIds = new HashSet<int>();
                HashSet<int> validWeaponIds = new HashSet<int>();
                HashSet<int> validBoxIds = new HashSet<int>();
                HashSet<int> validPetIds = new HashSet<int>();
                try
                {
                    List<ItemTemplateInfo> templates = GetAllTemplatesSafe();
                    foreach (ItemTemplateInfo t in templates)
                    {
                        if (t == null) continue;
                        allIds.Add(t.TemplateID);
                        if (t.CategoryID == 26)
                        {
                            cardIds.Add(t.TemplateID);
                        }
                    }

                    using ProduceBussiness db = new ProduceBussiness();
                    BallInfo[] balls = db.GetAllBall() ?? Array.Empty<BallInfo>();
                    HashSet<int> ballIds = new HashSet<int>(balls.Select(b => b.ID));

                    BallConfigInfo[] ballConfigs = db.GetAllBallConfig() ?? Array.Empty<BallConfigInfo>();
                    foreach (BallConfigInfo bc in ballConfigs)
                    {
                        bool commonOk = bc.Common <= 0 || ballIds.Count == 0 || ballIds.Contains(bc.Common);
                        bool specialOk = bc.Special <= 0 || ballIds.Count == 0 || ballIds.Contains(bc.Special);
                        if (commonOk && specialOk)
                        {
                            validWeaponIds.Add(bc.TemplateID);
                        }
                    }

                    ItemBoxInfo[] boxes = db.GetItemBoxInfos() ?? Array.Empty<ItemBoxInfo>();
                    foreach (ItemBoxInfo box in boxes)
                    {
                        validBoxIds.Add(box.ID);
                    }

                    PetTemplateInfo[] pets = db.GetAllPetTemplateInfo() ?? Array.Empty<PetTemplateInfo>();
                    foreach (PetTemplateInfo pet in pets)
                    {
                        validPetIds.Add(pet.TemplateID);
                    }
                    log.InfoFormat("ItemIntegrity loaded: templates={0}, weapons={1}, boxes={2}, pets={3}, cards={4}",
                        allIds.Count, validWeaponIds.Count, validBoxIds.Count, validPetIds.Count, cardIds.Count);
                }
                catch (Exception ex)
                {
                    log.Warn("Failed to load ItemIntegrity snapshot", ex);
                }

                _integrity = new ItemIntegritySnapshot
                {
                    AllTemplateIds = allIds,
                    ValidWeaponIds = validWeaponIds,
                    ValidBoxIds = validBoxIds,
                    ValidPetTemplateIds = validPetIds,
                    ValidCardIds = cardIds
                };
                return _integrity;
            }
        }

        private static string GetDisableReason(ItemTemplateInfo item)
        {
            if (item == null)
            {
                return "Không tồn tại trong DB (Shop_Goods)";
            }
            if (item.TemplateID <= 0 || item.TemplateID == 10200)
            {
                return "Vật phẩm hệ thống/tiền tệ — không gửi qua ô item";
            }
            if (string.IsNullOrWhiteSpace(item.Name))
            {
                return "Thiếu tên vật phẩm trong DB";
            }
            if (string.IsNullOrWhiteSpace(item.Pic) || item.Pic == "default")
            {
                return "Vật phẩm mặc định (Pic=default)";
            }
            if (item.MaxCount <= 0)
            {
                return "MaxCount không hợp lệ trong DB";
            }

            ItemIntegritySnapshot integrity = GetIntegrity();
            if (integrity.AllTemplateIds.Count > 0 && !integrity.AllTemplateIds.Contains(item.TemplateID))
            {
                return "Không tồn tại trong ItemMgr (DB)";
            }
            if ((item.CategoryID == 7 || item.CategoryID == 27)
                && integrity.ValidWeaponIds.Count > 0
                && !integrity.ValidWeaponIds.Contains(item.TemplateID))
            {
                return "Thiếu BallConfig trong DB (lỗi khi bắn)";
            }
            if (item.CategoryID == 11 && item.Property1 == 6
                && integrity.ValidBoxIds.Count > 0
                && !integrity.ValidBoxIds.Contains(item.TemplateID))
            {
                return "Thiếu dữ liệu mở rương (Shop_Goods_Box) trong DB";
            }
            if (item.CategoryID == 18
                && (item.Property5 <= 0 || (integrity.ValidCardIds.Count > 0 && !integrity.ValidCardIds.Contains(item.Property5))))
            {
                return "Thiếu dữ liệu Thẻ bài (Category 26) trong DB";
            }
            if (item.CategoryID == 35
                && (item.Property5 <= 0 || (integrity.ValidPetTemplateIds.Count > 0 && !integrity.ValidPetTemplateIds.Contains(item.Property5))))
            {
                return "Thiếu Pet_Template_Info trong DB";
            }
            return null;
        }

        private static bool IsDisplayable(ItemTemplateInfo item)
        {
            return item != null
                && !string.IsNullOrEmpty(item.Pic)
                && item.Pic != "default"
                && item.TemplateID > 0
                && item.TemplateID != 10200;
        }

        private static int TotalStats(ItemTemplateInfo item)
        {
            return item.Attack + item.Defence + item.Agility + item.Luck;
        }

        private static string ClassifyPropItem(ItemTemplateInfo item)
        {
            int tid = item.TemplateID;
            int p1 = item.Property1;
            string name = item.Name ?? "";
            string desc = item.Description ?? "";

            if (p1 == 31 || (tid >= 311000 && tid <= 313999))
            {
                return "beads";
            }
            if (p1 == 10)
            {
                if (CorePropP10Ids.Contains(tid))
                {
                    return "core";
                }
                if (FragmentNameRegex.IsMatch(name))
                {
                    return "fragment";
                }
                return "event";
            }
            if (p1 == 6)
            {
                if ((tid >= 130000 && tid <= 209999) || EventBoxRegex.IsMatch(name + " " + desc))
                {
                    return "event";
                }
                return "box";
            }
            return "core";
        }

        private static bool MatchesPropFilter(ItemTemplateInfo item, string filter)
        {
            string kind = ClassifyPropItem(item);
            return filter switch
            {
                "event" => kind == "event",
                "no_event" => kind != "event",
                "core" => kind == "core",
                "beads" => kind == "beads",
                "fragment" => kind == "fragment",
                "box" => kind == "box",
                _ => true
            };
        }

        private static string PropFilterLabel(string filter) => filter switch
        {
            "event" => "Đạo cụ Event",
            "no_event" => "Ẩn đạo cụ Event",
            "core" => "Cường hóa & Hỗ trợ",
            "beads" => "Châu báu",
            "fragment" => "Mảnh ghép",
            "box" => "Túi quà & Rương",
            _ => "Tất cả"
        };

        private static string TopNotchFilterLabel(string filter) => filter switch
        {
            "weapons" => "Vũ khí Legend & Thần Khí",
            "armor" => "Nón, Áo, Kính & Set Top",
            "jewelry" => "Trang sức, Cánh & Huy hiệu",
            "offhand" => "Vũ khí phụ Top",
            "beads" => "S-Châu báu Lv5",
            "upgrade" => "Mũi khoan, Đá & Nâng cấp",
            "pets" => "Pet 5 Sao & Trang bị Pet",
            _ => "Tất cả vật phẩm Top-Notch"
        };

        private static List<ItemTemplateInfo> GetAllTemplatesSafe()
        {
            List<ItemTemplateInfo> all = ItemMgr.GetAllTemplates();
            if (all != null && all.Count > 0)
            {
                return all;
            }
            using ProduceBussiness business = new ProduceBussiness();
            return new List<ItemTemplateInfo>(business.GetAllGoods());
        }

        private static ItemTemplateInfo[] GetTopNotchItems(string group)
        {
            List<ItemTemplateInfo> all = GetAllTemplatesSafe();
            Dictionary<int, ItemTemplateInfo> byId = new Dictionary<int, ItemTemplateInfo>(all.Count);
            foreach (ItemTemplateInfo it in all)
            {
                if (IsDisplayable(it) && GetDisableReason(it) == null && !byId.ContainsKey(it.TemplateID))
                {
                    byId[it.TemplateID] = it;
                }
            }

            List<ItemTemplateInfo> result = new List<ItemTemplateInfo>();
            HashSet<int> seen = new HashSet<int>();
            void AddRange(IEnumerable<ItemTemplateInfo> list)
            {
                foreach (ItemTemplateInfo it in list)
                {
                    if (it != null && seen.Add(it.TemplateID))
                    {
                        result.Add(it);
                    }
                }
            }

            bool allGroups = group == "all";

            if (allGroups || group == "weapons")
            {
                // Deduplicate multi-stage weapon templates (e.g. 7196..71964) by name, keeping the highest tier
                IEnumerable<ItemTemplateInfo> topW7 = byId.Values
                    .Where(it => it.CategoryID == 7 && it.Quality >= 5 && it.Property7 >= 275)
                    .GroupBy(it => (it.Name ?? "").Trim().ToLowerInvariant())
                    .Select(g => g.OrderByDescending(x => x.Property7)
                                  .ThenByDescending(TotalStats)
                                  .ThenByDescending(x => x.TemplateID)
                                  .First())
                    .OrderByDescending(x => x.Property7)
                    .ThenByDescending(TotalStats);
                AddRange(topW7);

                IEnumerable<ItemTemplateInfo> topW27 = byId.Values
                    .Where(it => it.CategoryID == 27 && it.Quality >= 5 && it.Property7 >= 267)
                    .GroupBy(it => (it.Name ?? "").Trim().ToLowerInvariant())
                    .Select(g => g.OrderByDescending(x => x.Property7)
                                  .ThenByDescending(TotalStats)
                                  .ThenByDescending(x => x.TemplateID)
                                  .First())
                    .OrderByDescending(x => x.Property7)
                    .ThenByDescending(TotalStats);
                AddRange(topW27);
            }

            if (allGroups || group == "armor")
            {
                AddRange(byId.Values
                    .Where(it => it.CategoryID == 1 && it.Quality >= 4 && it.Property7 >= 60 && TotalStats(it) >= 42)
                    .OrderByDescending(TotalStats).ThenByDescending(x => x.TemplateID));
                AddRange(byId.Values
                    .Where(it => it.CategoryID == 5 && it.Quality >= 4 && it.Property7 >= 60 && TotalStats(it) >= 42)
                    .OrderByDescending(TotalStats).ThenByDescending(x => x.TemplateID));
                AddRange(byId.Values
                    .Where(it => it.CategoryID == 2 && it.Quality >= 4 && TotalStats(it) >= 60)
                    .OrderByDescending(TotalStats).ThenByDescending(x => x.TemplateID));
                AddRange(byId.Values
                    .Where(it => it.CategoryID == 13 && it.Quality >= 4 && TotalStats(it) >= 100)
                    .OrderByDescending(TotalStats).ThenByDescending(x => x.TemplateID));
            }

            if (allGroups || group == "jewelry")
            {
                AddRange(byId.Values
                    .Where(it => (it.CategoryID == 8 && it.Quality >= 6 && TotalStats(it) >= 2000)
                              || (it.CategoryID == 28 && TotalStats(it) >= 600))
                    .OrderByDescending(TotalStats).ThenByDescending(x => x.TemplateID));
                AddRange(byId.Values
                    .Where(it => (it.CategoryID == 9 && it.Quality >= 6 && TotalStats(it) >= 2500)
                              || (it.CategoryID == 29 && TotalStats(it) >= 600))
                    .OrderByDescending(TotalStats).ThenByDescending(x => x.TemplateID));
                AddRange(byId.Values
                    .Where(it => it.CategoryID == 14 && (it.Quality >= 5 || TotalStats(it) >= 100))
                    .OrderByDescending(TotalStats).ThenByDescending(x => x.TemplateID));
                AddRange(byId.Values
                    .Where(it => it.CategoryID == 15 && TotalStats(it) >= 180)
                    .OrderByDescending(TotalStats).ThenByDescending(x => x.TemplateID));
                AddRange(byId.Values
                    .Where(it => it.CategoryID == 40 && it.Quality >= 5 && TotalStats(it) >= 240)
                    .OrderByDescending(TotalStats).ThenByDescending(x => x.TemplateID));
            }

            if (allGroups || group == "offhand")
            {
                AddRange(byId.Values
                    .Where(it => (it.CategoryID == 17 || it.CategoryID == 31) && it.Quality >= 5 && (it.Property7 >= 700 || TotalStats(it) >= 160))
                    .OrderByDescending(x => x.CategoryID == 17 ? 1 : 0)
                    .ThenByDescending(TotalStats)
                    .ThenByDescending(x => x.Property7));
            }

            if (allGroups || group == "beads")
            {
                IEnumerable<ItemTemplateInfo> sBeads5 = byId.Values
                    .Where(it => it.CategoryID == 11
                              && it.Property1 == 31
                              && it.Quality >= 5
                              && it.Name != null
                              && it.Name.TrimStart().StartsWith("S", StringComparison.OrdinalIgnoreCase)
                              && it.Name.IndexOf("Lv5", StringComparison.OrdinalIgnoreCase) >= 0)
                    .OrderBy(it => it.TemplateID == 313511 ? 0 : it.TemplateID == 313512 ? 1 : it.Property2 == 3 ? 2 : it.Property2 == 1 ? 3 : 4)
                    .ThenBy(it => it.TemplateID);
                AddRange(sBeads5);
            }

            if (allGroups || group == "upgrade")
            {
                foreach (int id in TopNotchUpgradeIds)
                {
                    if (byId.TryGetValue(id, out ItemTemplateInfo item))
                    {
                        AddRange(new[] { item });
                    }
                }
            }

            if (allGroups || group == "pets")
            {
                IEnumerable<ItemTemplateInfo> topPets = byId.Values
                    .Where(it => it.CategoryID == 35
                              && it.TemplateID >= 35140401
                              && !LowerStarPetRegex.IsMatch((it.Name ?? "").Trim()))
                    .GroupBy(it => (it.Name ?? "").Trim().ToLowerInvariant())
                    .Select(g => g.OrderByDescending(x => x.TemplateID).First())
                    .OrderByDescending(x => x.TemplateID);
                AddRange(topPets);

                AddRange(byId.Values
                    .Where(it => (it.CategoryID == 50 || it.CategoryID == 51 || it.CategoryID == 52) && it.Quality >= 6)
                    .OrderBy(it => it.CategoryID)
                    .ThenByDescending(x => x.TemplateID));
            }

            return result.ToArray();
        }

        public static string Load_ItemIcon2(int Slot, int page_number, bool show_smartpaginator)
        {
            using ProduceBussiness business = new ProduceBussiness();
            ItemTemplateInfo[] items = business.GetFusionType();
            string html = "<table>"
                + IconGrid(items, page_number, 20, 5, item => item.TemplateID + "," + Slot)
                + "</table></div><span style=\"font-size:12px; color:#FF0000\">Tips: Click vào Items bạn cần, chương trình sẻ tự động thêm Item vào slot.</span>";
            if (show_smartpaginator)
            {
                html += Paginator(items.Length, 3, 20, "loading_ItemIcon2(" + Slot + ", newPage, false);");
            }
            return html;
        }

        /// <param name="Keys">the slot options, "validDays.strengthen.attack.defend.agility.luck"; "default" for a newly
        /// attached item: permanent, and composed to MAX_COMPOSE when the item can be composed. The page reads the
        /// options back from the returned image's alt text into the slot.</param>
        public static string AddItemsMail(int GoodIDs, string Keys, int isPopup)
        {
            using ProduceBussiness business = new ProduceBussiness();
            ItemTemplateInfo item = business.GetSingleGoods(GoodIDs);
            if (item == null)
            {
                return "";
            }
            if (Keys == "default")
            {
                int compose = item.CanCompose ? Setting("MAX_COMPOSE", 50) : 0;
                Keys = "0.0." + compose + "." + compose + "." + compose + "." + compose;
            }
            string popup = (item.CanCompose || item.CanStrengthen) && isPopup == 1
                ? item.TemplateID + ",ItemsInfo." + Encode(Keys) + ",popupInfo"
                : item.TemplateID + ",ItemsInfo,popup";
            return ItemHtml.Icon(ItemHtml.IconUrl(item), "class=\"personPopupTrigger\" alt=\"" + popup + "\"");
        }

        /// <summary>The user name, else the nickname, else the character ID.</summary>
        private static PlayerInfo FindPlayer(PlayerBussiness business, string name)
        {
            if (string.IsNullOrWhiteSpace(name))
            {
                return null;
            }
            PlayerInfo player = business.GetUserSingleByUserName(name) ?? business.GetUserSingleByNickName(name);
            if (player == null && int.TryParse(name, out int id))
            {
                player = business.GetUserSingleByUserID(id);
            }
            return player;
        }

        /// <param name="clickArgs">arguments of the call_addItems(...) click handler for an item</param>
        private static string IconGrid(ItemTemplateInfo[] items, int page, int perPage, int perRow, Func<ItemTemplateInfo, string> clickArgs)
        {
            int i = Math.Max(perPage * page - perPage, 0);
            int end = Math.Min(perPage * page, items.Length);
            string html = "";
            do
            {
                html += "<tr>";
                for (int s = 0; s < perRow && i < end; s++, i++)
                {
                    ItemTemplateInfo item = items[i];
                    int id = item.TemplateID;
                    string disableReason = GetDisableReason(item);
                    if (disableReason == null)
                    {
                        html += "<td class=\"item-tile\">";
                        html += ItemHtml.IconBox(ItemHtml.Icon(ItemHtml.IconUrl(item), "class=\"personPopupTrigger\" onclick=\"call_addItems("
                            + clickArgs(item) + ");\" alt=\"" + id + ",ItemsInfo,popup\"", "cursor: pointer; "));
                    }
                    else
                    {
                        string tip = Encode("Đã tắt (lỗi DB): " + disableReason + " [ID: " + id + "]");
                        html += "<td class=\"item-tile item-disabled\" title=\"" + tip + "\">";
                        html += "<div class=\"item-disabled-wrap\">"
                            + ItemHtml.IconBox(ItemHtml.Icon(ItemHtml.IconUrl(item), "class=\"personPopupTrigger\" alt=\"" + id + ",ItemsInfo,popup\"", "opacity: 0.35; filter: grayscale(85%); cursor: not-allowed; "))
                            + "<span class=\"item-disabled-badge\" title=\"" + tip + "\">&#9888; Lỗi DB</span>"
                            + "</div>";
                    }
                    html += "</td>";
                }
                html += "</tr>";
            } while (i < end);
            return html;
        }

        private static string Paginator(int total, int length, int perPage, string onChange)
        {
            return "<script type=\"text/javascript\">$(function() {$('#show_smartpaginator').smartpaginator({ totalrecords: " + total
                + ",length: " + Math.Max(length, 5) + ", recordsperpage: " + perPage + ", controlClass:'pager2', onchange: function (newPage) {"
                + onChange + "}});});</script>";
        }

        /// <summary>The Server_Config options the "Cấu hình" page (Admin/serverConfig.aspx) can switch on and off.</summary>
        private static readonly string[] GameOptions =
        {
            nameof(GameProperties.CardResetAlwaysMax),
            nameof(GameProperties.TexpNoDailyLimit),
            nameof(GameProperties.ItemAdvanceAlwaysSucceed),
            nameof(GameProperties.WishBeadAlwaysSucceed),
            nameof(GameProperties.StrengthenAlwaysSucceed),
            nameof(GameProperties.FreeMatchCountsAsGuildWar),
            nameof(GameProperties.SkipCheckCode),
            nameof(GameProperties.BotMatchIgnoreAimTime),
        };

        /// <summary>The current value of each game option; an option missing from Server_Config has its GameProperties default.</summary>
        public static Dictionary<string, bool> GetGameOptions()
        {
            Dictionary<string, bool> options = new Dictionary<string, bool>();
            using ServiceBussiness business = new ServiceBussiness();
            foreach (string name in GameOptions)
            {
                ServerProperty property = business.GetServerPropertyByKey(name);
                options[name] = property != null && bool.TryParse(property.Value, out bool on) ? on : DefaultOf(name);
            }
            return options;
        }

        private static bool DefaultOf(string name)
        {
            ConfigPropertyAttribute attribute = typeof(GameProperties).GetField(name)?.GetCustomAttribute<ConfigPropertyAttribute>();
            return attribute?.DefaultValue is bool value && value;
        }

        /// <summary>
        /// Saves one game option, then asks the center server to make every server re-read Server_Config.
        /// Saved is false for an unknown option or a database error; Reloaded is false when the center
        /// server could not be reached (the value then applies at the next game server start).
        /// </summary>
        public static object SetGameOption(string Name, bool Value)
        {
            if (Array.IndexOf(GameOptions, Name) < 0)
            {
                return new { Saved = false, Reloaded = false };
            }
            bool saved;
            using (ServiceBussiness business = new ServiceBussiness())
            {
                saved = business.UpdateServerPropertyByKey(Name, Value.ToString());
            }
            bool reloaded = false;
            if (saved)
            {
                log.InfoFormat("Game option {0} = {1}", Name, Value);
                try
                {
                    using CenterServiceClient center = new CenterServiceClient();
                    reloaded = center.Reload(eReloadType.gameproperties.ToString());
                }
                catch (Exception e)
                {
                    log.Warn("Reloading the game options on the servers failed", e);
                }
            }
            return new { Saved = saved, Reloaded = reloaded };
        }

        /// <summary>Seconds a PvP room waits for a human before a bot joins (Server_Config "AutoBotWaitSeconds", default 5).</summary>
        public static int GetBotWaitSeconds()
        {
            using ServiceBussiness business = new ServiceBussiness();
            ServerProperty property = business.GetServerPropertyByKey("AutoBotWaitSeconds");
            return property != null && int.TryParse(property.Value, out int seconds) ? seconds : 5;
        }

        /// <summary>The fighting server re-reads this value every few seconds.</summary>
        public static object SetBotWaitSeconds(int Seconds)
        {
            if (Seconds < 0 || Seconds > 600)
            {
                return new { Saved = false };
            }
            using ServiceBussiness business = new ServiceBussiness();
            bool saved = business.UpdateServerPropertyByKey("AutoBotWaitSeconds", Seconds.ToString());
            if (saved) log.InfoFormat("AutoBotWaitSeconds = {0}", Seconds);
            return new { Saved = saved };
        }

        /// <summary>The server notices (Edictum_List) for the "Thông báo" page (Admin/notice.aspx).</summary>
        public static object GetEdictums()
        {
            using ProduceBussiness business = new ProduceBussiness();
            List<object> list = new List<object>();
            foreach (EdictumInfo info in business.GetAllEdictum())
            {
                list.Add(new
                {
                    info.ID,
                    info.Title,
                    Text = (info.Text ?? "").Replace("\r\n", "\n"),
                    BeginDate = info.BeginDate.ToString("yyyy-MM-dd"),
                    EndDate = info.EndDate.ToString("yyyy-MM-dd"),
                });
            }
            return list;
        }

        /// <summary>
        /// Adds (ID 0) or updates a server notice, then asks the game servers to reload the notice list.
        /// Players see a notice from BeginDate until the day before EndDate, when they log in.
        /// </summary>
        public static object SaveEdictum(int ID, string Title, string Text, string BeginDate, string EndDate)
        {
            if (string.IsNullOrWhiteSpace(Title)
                || !DateTime.TryParse(BeginDate, out DateTime begin) || !DateTime.TryParse(EndDate, out DateTime end))
            {
                return new { Saved = false, Reloaded = false };
            }
            EdictumInfo info = new EdictumInfo
            {
                ID = ID,
                Title = Title.Trim(),
                // only \n: the Flash client breaks the line at \r and again at \n, so \r\n shows a blank line
                Text = (Text ?? "").Replace("\r\n", "\n").Replace("\r", "\n"),
                BeginDate = begin.Date,
                EndDate = end.Date,
            };
            bool saved;
            using (ProduceBussiness business = new ProduceBussiness())
            {
                saved = business.SaveEdictum(info);
            }
            if (saved)
            {
                log.InfoFormat("Server notice {0} saved: {1}", ID == 0 ? "(new)" : ID.ToString(), info.Title);
            }
            return new { Saved = saved, Reloaded = saved && ReloadEdictums() };
        }

        public static object DeleteEdictum(int ID)
        {
            bool deleted;
            using (ProduceBussiness business = new ProduceBussiness())
            {
                deleted = business.DeleteEdictum(ID);
            }
            if (deleted)
            {
                log.InfoFormat("Server notice {0} deleted", ID);
            }
            return new { Saved = deleted, Reloaded = deleted && ReloadEdictums() };
        }

        /// <summary>The game servers keep the list of notices (not their text): false when the center server is not reachable.</summary>
        private static bool ReloadEdictums()
        {
            try
            {
                using CenterServiceClient center = new CenterServiceClient();
                return center.Reload(eReloadType.edictum.ToString());
            }
            catch (Exception e)
            {
                log.Warn("Reloading the server notices on the game servers failed", e);
                return false;
            }
        }

        private static string NotBuiltYet()
        {
            return "<script type=\"text/javascript\">tb_showMiniPanel();</script>";
        }
    }
}
