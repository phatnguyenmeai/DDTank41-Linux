<%@ Page Title="" Language="C#" MasterPageFile="~/Site.Master" AutoEventWireup="true" CodeBehind="sendMail5Item.aspx.cs" Inherits="AdminGunny.Admin.sendMail5Item" %>
<asp:Content ID="Content1" ContentPlaceHolderID="HeadContent" runat="server">
    <style type="text/css">
        .send-shell {
            display: flex;
            flex-direction: column;
            gap: 18px;
        }

        /* Sub-tabs: Gửi Vật Phẩm / Gửi Xu */
        .subtab-bar {
            display: flex;
            align-items: center;
            justify-content: space-between;
            flex-wrap: wrap;
            gap: 12px;
        }

        .subtabs {
            display: inline-flex;
            gap: 6px;
            background: rgba(2, 6, 23, 0.58);
            border: 1px solid rgba(148, 163, 184, 0.2);
            border-radius: 14px;
            padding: 5px;
        }

        .subtab-btn {
            border: none;
            background: transparent;
            color: #94a3b8;
            font-family: inherit;
            font-size: 14px;
            font-weight: 700;
            padding: 9px 18px;
            border-radius: 10px;
            cursor: pointer;
            transition: all 0.2s ease;
        }

        .subtab-btn:hover {
            color: #fff;
        }

        .subtab-btn.active {
            background: linear-gradient(135deg, #fde68a 0%, #fbbf24 55%, #f59e0b 100%);
            color: #1c1000;
            box-shadow: 0 6px 18px rgba(245, 158, 11, 0.36);
        }

        /* Quick Search by Item ID */
        .quick-search {
            display: flex;
            align-items: center;
            gap: 8px;
        }

        .quick-search input[type="text"] {
            width: 195px;
            height: 38px;
        }

        .quick-search .btn-search {
            height: 38px;
            padding: 0 14px;
            border-radius: 10px;
            border: 1px solid rgba(56, 189, 248, 0.45);
            background: rgba(56, 189, 248, 0.16);
            color: #bae6fd;
            font-weight: 700;
            cursor: pointer;
            transition: all 0.18s ease;
        }

        .quick-search .btn-search:hover {
            background: #38bdf8;
            color: #082f49;
        }

        /* Main 2-column layout for Gửi Vật Phẩm */
        .mail-grid {
            display: grid;
            grid-template-columns: minmax(380px, 470px) 1fr;
            gap: 18px;
            align-items: start;
        }

        .panel-card {
            background: rgba(2, 6, 23, 0.48);
            border: 1px solid rgba(148, 163, 184, 0.18);
            border-radius: 18px;
            padding: 18px;
            box-shadow: inset 0 1px 0 rgba(255, 255, 255, 0.05);
        }

        .card-head {
            display: flex;
            align-items: center;
            justify-content: space-between;
            margin-bottom: 14px;
            padding-bottom: 10px;
            border-bottom: 1px solid rgba(148, 163, 184, 0.14);
        }

        .card-title {
            font-size: 15px;
            font-weight: 800;
            color: #fde68a;
            letter-spacing: 0.01em;
        }

        .card-badge {
            font-size: 11.5px;
            font-weight: 600;
            color: #cbd5e1;
            padding: 3px 10px;
            border-radius: 999px;
            background: rgba(30, 41, 59, 0.8);
            border: 1px solid rgba(148, 163, 184, 0.2);
        }

        /* Form Fields */
        .form-row {
            margin-bottom: 12px;
        }

        .form-row label {
            display: block;
            font-size: 12.5px;
            font-weight: 600;
            color: #cbd5e1;
            margin-bottom: 5px;
        }

        .form-row input[type="text"],
        .form-row textarea,
        .form-row select {
            width: 100%;
        }

        .form-row textarea {
            height: 82px;
            resize: vertical;
        }

        .form-split {
            display: grid;
            grid-template-columns: 1fr 140px;
            gap: 10px;
        }

        .tip-banner {
            font-size: 12px;
            line-height: 1.5;
            color: #fde68a;
            background: rgba(251, 191, 36, 0.09);
            border: 1px solid rgba(251, 191, 36, 0.25);
            border-radius: 10px;
            padding: 8px 11px;
            margin-bottom: 14px;
        }

        /* 5 Attachment Slots + Send CTA */
        .slots-grid {
            display: grid;
            grid-template-columns: repeat(3, 1fr);
            gap: 10px;
        }

        .slot-card {
            background: rgba(15, 23, 42, 0.78);
            border: 1px solid rgba(148, 163, 184, 0.22);
            border-radius: 14px;
            overflow: hidden;
            display: flex;
            flex-direction: column;
            transition: border-color 0.2s, transform 0.2s;
        }

        .slot-card:hover {
            border-color: rgba(251, 191, 36, 0.55);
            transform: translateY(-1px);
        }

        .slot-preview {
            height: 84px;
            display: flex;
            align-items: center;
            justify-content: center;
            background: radial-gradient(circle at center, rgba(251, 191, 36, 0.08), rgba(2, 6, 23, 0.7));
            padding: 6px;
            text-align: center;
        }

        .slot-preview img {
            max-width: 68px !important;
            max-height: 68px !important;
            object-fit: contain;
            filter: drop-shadow(0 4px 10px rgba(0, 0, 0, 0.55));
        }

        .slot-empty {
            font-size: 12px;
            font-weight: 600;
            color: #64748b;
        }

        .slot-actions {
            display: grid;
            grid-template-columns: 1fr 1fr;
            border-top: 1px solid rgba(148, 163, 184, 0.16);
        }

        .slot-btn {
            border: none;
            background: rgba(30, 41, 59, 0.65);
            color: #cbd5e1;
            font-family: inherit;
            font-size: 11.5px;
            font-weight: 700;
            padding: 7px 4px;
            cursor: pointer;
            transition: all 0.16s ease;
        }

        .slot-btn + .slot-btn {
            border-left: 1px solid rgba(148, 163, 184, 0.16);
        }

        .slot-btn.opt:hover {
            background: rgba(56, 189, 248, 0.22);
            color: #7dd3fc;
        }

        .slot-btn.del:hover {
            background: rgba(244, 63, 94, 0.22);
            color: #fda4af;
        }

        .slot-send-box {
            display: flex;
            flex-direction: column;
            align-items: stretch;
            justify-content: center;
            gap: 8px;
            padding: 10px;
            border-radius: 14px;
            background: linear-gradient(145deg, rgba(251, 191, 36, 0.14), rgba(16, 185, 129, 0.1));
            border: 1px dashed rgba(251, 191, 36, 0.45);
        }

        #Button1.btn-send-mail {
            width: 100%;
            height: 54px;
            border: none;
            border-radius: 12px;
            font-size: 15px;
            font-weight: 800;
            color: #1c1000;
            background: linear-gradient(135deg, #fef08a 0%, #fbbf24 50%, #f97316 100%);
            box-shadow: 0 10px 24px rgba(245, 158, 11, 0.4);
            cursor: pointer;
        }

        #Button1.btn-send-mail:hover {
            transform: translateY(-2px);
            box-shadow: 0 14px 28px rgba(249, 115, 22, 0.5);
        }

        .btn-clear-form {
            width: 100%;
            padding: 6px 8px;
            border-radius: 8px;
            border: 1px solid rgba(148, 163, 184, 0.25);
            background: rgba(15, 23, 42, 0.7);
            color: #94a3b8;
            font-size: 11.5px;
            font-weight: 600;
            cursor: pointer;
        }

        .btn-clear-form:hover {
            color: #fff;
            border-color: rgba(248, 250, 252, 0.4);
        }

        /* Right Panel: Item Catalog + Categories */
        .catalog-body {
            display: grid;
            grid-template-columns: 1fr 165px;
            gap: 14px;
            align-items: start;
        }

        #list_Items {
            min-height: 446px;
            background: rgba(15, 23, 42, 0.65);
            border: 1px solid rgba(148, 163, 184, 0.16);
            border-radius: 14px;
            padding: 12px;
            overflow: auto;
        }

        #list_Items > div:first-child {
            color: #fde68a !important;
            font-size: 15px !important;
            margin: 0 0 10px 0 !important;
            height: auto !important;
        }

        #list_Items table {
            width: 100%;
            border-collapse: separate;
            border-spacing: 8px;
        }

        #list_Items table td {
            background: rgba(2, 6, 23, 0.65);
            border: 1px solid rgba(148, 163, 184, 0.18);
            border-radius: 12px;
            padding: 4px;
            text-align: center;
            transition: all 0.18s ease;
            cursor: pointer;
        }

        #list_Items table td:hover {
            border-color: #fbbf24;
            background: rgba(251, 191, 36, 0.14);
            transform: translateY(-2px);
            box-shadow: 0 8px 20px rgba(251, 191, 36, 0.16);
        }

        #list_Items span {
            color: #94a3b8 !important;
            display: block;
            margin-top: 8px;
            font-size: 12px !important;
        }

        .grid-loading {
            display: flex;
            flex-direction: column;
            align-items: center;
            justify-content: center;
            gap: 10px;
            min-height: 360px;
            color: #94a3b8;
            font-size: 13px;
        }

        /* Category Sidebar (rendered by ShowLoadMenu -> #NavigationMenu2) */
        .cat-sidebar {
            max-height: 446px;
            overflow-y: auto;
            padding-right: 4px;
        }

        .cat-sidebar::-webkit-scrollbar {
            width: 6px;
        }
        .cat-sidebar::-webkit-scrollbar-thumb {
            background: rgba(148, 163, 184, 0.3);
            border-radius: 999px;
        }

        #NavigationMenu2 ul.level1 {
            display: flex !important;
            flex-direction: column !important;
            gap: 4px !important;
            list-style: none !important;
            padding: 0 !important;
            margin: 0 !important;
        }

        #NavigationMenu2 ul.level1 li a {
            display: block !important;
            width: 100%;
            padding: 7px 11px !important;
            border-radius: 9px !important;
            background: rgba(15, 23, 42, 0.72) !important;
            border: 1px solid rgba(148, 163, 184, 0.16) !important;
            color: #cbd5e1 !important;
            font-size: 12.5px !important;
            font-weight: 600 !important;
            text-align: left;
            transition: all 0.16s ease;
        }

        #NavigationMenu2 ul.level1 li a:hover {
            background: rgba(251, 191, 36, 0.16) !important;
            border-color: rgba(251, 191, 36, 0.45) !important;
            color: #fff !important;
            transform: translateX(2px);
        }

        #NavigationMenu2 ul.level1 li a.cat-active {
            background: linear-gradient(135deg, #fde68a 0%, #f59e0b 100%) !important;
            border-color: transparent !important;
            color: #1c1000 !important;
            font-weight: 800 !important;
        }

        #show_smartpaginator {
            margin-top: 12px;
        }

        /* Send Money Tab */
        .money-wrap {
            display: none;
            max-width: 560px;
            margin: 6px auto;
        }

        .money-grid {
            display: grid;
            grid-template-columns: 1fr 1fr 1fr;
            gap: 12px;
            margin-bottom: 14px;
        }

        .preset-row {
            display: flex;
            align-items: center;
            flex-wrap: wrap;
            gap: 8px;
            margin-bottom: 18px;
        }

        .preset-label {
            font-size: 12px;
            color: #94a3b8;
            font-weight: 600;
        }

        .preset-chip {
            padding: 5px 11px;
            border-radius: 999px;
            border: 1px solid rgba(52, 211, 153, 0.4);
            background: rgba(16, 185, 129, 0.14);
            color: #a7f3d0;
            font-size: 12px;
            font-weight: 700;
            cursor: pointer;
            transition: all 0.16s ease;
        }

        .preset-chip:hover {
            background: #10b981;
            color: #022c22;
        }

        #TxtSend.btn-send-money {
            width: 100%;
            height: 46px;
            border: none;
            border-radius: 12px;
            font-size: 15px;
            font-weight: 800;
            color: #031522;
            background: linear-gradient(135deg, #6ee7b7 0%, #10b981 52%, #0284c7 100%);
            box-shadow: 0 10px 24px rgba(16, 185, 129, 0.36);
            cursor: pointer;
        }

        #TxtSend.btn-send-money:hover {
            transform: translateY(-2px);
            box-shadow: 0 14px 28px rgba(14, 165, 233, 0.45);
        }

        @media (max-width: 980px) {
            .mail-grid {
                grid-template-columns: 1fr;
            }
        }

        @media (max-width: 640px) {
            .catalog-body {
                grid-template-columns: 1fr;
            }
            .cat-sidebar {
                max-height: 160px;
            }
            .money-grid {
                grid-template-columns: 1fr;
            }
        }
    </style>

    <script type="text/javascript">
        var btn_close = '<p style="width:100%; text-align:center; margin-top:12px;"><a href="javascript:void(0);" onclick="hide_customitem();">Đóng</a></p>';

        function custom_Items(slotIDs, keys) {
            var HiddenItem = $("#HiddenItem" + slotIDs);
            var msgbox = $("#custom_ItemsContent");
            msgbox.html('<img src="../Images/uber-loading.gif"/>');
            if (HiddenItem.val() != "") {
                $.ajax({
                    type: 'GET',
                    url: 'customItem.aspx',
                    data: 'IDs=' + HiddenItem.val() + '&keys=' + keys + ',' + slotIDs,
                    success: function (data) {
                        show_customitem();
                        $('#custom_ItemsContent').html(data);
                        showSlotOptions(slotIDs);
                    }
                });
            } else {
                show_customitem();
                $('#custom_ItemsContent').html("Ô #" + slotIDs + " đang trống, hãy chọn vật phẩm trước!" + btn_close);
            }
        }

        function call_checkcount(count, getIDs) {
            var raw = $.trim($("#TxtCount").val());
            var maxmincount = parseInt(raw, 10);
            var HiddenCount = $("#HiddenCount" + getIDs);
            if (raw == '' || isNaN(maxmincount)) {
                $("#miniPanelContent").html("Bạn phải nhập một số hợp lệ từ 1 đến " + count + "!");
                tb_showMiniPanel();
                return false;
            }
            if (maxmincount < 1) {
                $("#miniPanelContent").html("Số lượng nhỏ nhất là 1.");
                tb_showMiniPanel();
            } else if (maxmincount > count) {
                $("#miniPanelContent").html("Số lượng lớn nhất là " + count + ".");
                tb_showMiniPanel();
            } else {
                hide_printTBCount();
                HiddenCount.val(maxmincount);
            }
        }

        function printTBCount(count, getIDs) {
            var container = '<div id="get_count">'
                + '<div style="font-weight:800;color:#fde68a;margin-bottom:10px;text-align:center;">Nhập số lượng vật phẩm</div>'
                + '<div style="display:flex;align-items:center;justify-content:center;gap:10px;margin-bottom:14px;">'
                + '<label for="TxtCount" style="color:#cbd5e1;font-weight:600;">Số lượng (1-' + count + '):</label>'
                + '<input id="TxtCount" style="width:90px;text-align:center;" value="1" type="text" />'
                + '</div>'
                + '<div style="text-align:center;">'
                + '<input id="Bt_checkcount" onclick="call_checkcount(' + count + ', ' + getIDs + ');" type="button" value="Xác nhận" />'
                + '</div></div>';
            $("#printTBCount").html(container);
            show_printTBCount();
            setTimeout(function () { $("#TxtCount").focus().select(); }, 50);
        }

        function call_addItems(GoodIDs, count) {
            var msgbox;
            var errors = 0;
            for (var s = 1; s <= 5; s++) {
                if ($("#HiddenItem" + s).val() == "") {
                    $("#HiddenItem" + s).val(GoodIDs);
                    msgbox = $("#td_item" + s);
                    if (count > 1) {
                        printTBCount(count, s);
                    } else {
                        $("#HiddenCount" + s).val("1");
                    }
                    break;
                }
                if (s === 5) {
                    errors = 1;
                    $("#miniPanelContent").html("Đã đạt tối đa 5 vật phẩm đính kèm! Hãy xóa bớt hoặc gửi thư trước.");
                    tb_showMiniPanel();
                }
            }
            if (errors == 0 && msgbox) {
                msgbox.html('<img src="../Images/uber-loading.gif"/>');
                jQuery.ajax({
                    type: "POST",
                    url: "mainRequest.ashx/AddItemsMail",
                    data: "{GoodIDs:" + GoodIDs + ",Keys:'default',isPopup:1}",
                    contentType: "application/json; charset=utf-8",
                    dataType: "json",
                    success: function (message) {
                        msgbox.html(message.d);
                        setSlotOptions(msgbox.attr("id").replace("td_item", ""), message.d);
                    },
                    error: function (errormessage) {
                        msgbox.html(errormessage.responseText);
                    }
                });
            }
        }

        function clearForm() {
            var currentUser = $("#TxtUserName").val();
            $('#mainForm').resetForm();
            $("#TextArea1").val("");
            $("#TxtTitle").val("");
            $("#TxtUserName").val(currentUser);
            for (var s = 1; s < 6; s++) {
                $("#HiddenCount" + s).val("1");
                $("#HiddenValid" + s).val("0");
                $("#HiddenStreng" + s).val("0");
                $("#HiddenAttack" + s).val("0");
                $("#HiddenDefend" + s).val("0");
                $("#HiddenAgility" + s).val("0");
                $("#HiddenLuck" + s).val("0");
                del_ItemsAtt(s);
            }
        }

        function call_SendMail() {
            var selectedBind = $("#SelectBind option:selected").val();
            var TxtContent = $("#TextArea1").val();
            var TxtUserName = $.trim($("#TxtUserName").val());
            var TxtTitle = $("#TxtTitle").val();
            var MainParam = "";
            for (var s = 1; s < 6; s++) {
                MainParam += $("#HiddenItem" + s).val() + ",";
                MainParam += $("#HiddenCount" + s).val() + ",";
                MainParam += $("#HiddenValid" + s).val() + ",";
                MainParam += $("#HiddenStreng" + s).val() + ",";
                MainParam += $("#HiddenAttack" + s).val() + ",";
                MainParam += $("#HiddenDefend" + s).val() + ",";
                MainParam += $("#HiddenAgility" + s).val() + ",";
                MainParam += $("#HiddenLuck" + s).val() + ",";
                MainParam += selectedBind + "|";
            }
            if ($("#HiddenItem1").val() == "" && $("#HiddenItem2").val() == "" && $("#HiddenItem3").val() == "" && $("#HiddenItem4").val() == "" && $("#HiddenItem5").val() == "") {
                MainParam = "";
            }

            tb_showMiniPanel();
            var msgbox = $("#miniPanelContent");
            if (TxtUserName == "") {
                msgbox.html('Bạn chưa nhập Tài khoản nhận!');
                return;
            }
            msgbox.html('<img src="../Images/uber-loading.gif"/>');
            jQuery.ajax({
                type: "POST",
                url: "mainRequest.ashx/SendMailByAdmin",
                data: JSON.stringify({ title: TxtTitle, content: TxtContent, UserName: TxtUserName, param: MainParam }),
                contentType: "application/json; charset=utf-8",
                dataType: "json",
                success: function (message) {
                    clearForm();
                    rememberReceiver(TxtUserName);
                    msgbox.html(message.d);
                },
                error: function (errormessage) {
                    msgbox.html(errormessage.responseText);
                }
            });
        }

        function fillMoneyPreset(amount) {
            $("#TxtMoney").val(amount);
            $("#TxtGold").val(amount);
            $("#TxtGiftToken").val(amount);
        }

        function call_sendMoney() {
            tb_showMiniPanel();
            var msgbox = $("#miniPanelContent");
            var UserName = $.trim(String($("#TxtUserMoney").val()));
            var rawGold = $.trim($("#TxtGold").val());
            var rawMoney = $.trim($("#TxtMoney").val());
            var rawGift = $.trim($("#TxtGiftToken").val());
            var Gold = rawGold === "" ? 0 : parseInt(rawGold, 10);
            var Money = rawMoney === "" ? 0 : parseInt(rawMoney, 10);
            var GiftToken = rawGift === "" ? 0 : parseInt(rawGift, 10);

            if (UserName == "") {
                msgbox.html("Bạn chưa nhập tài khoản nhận!");
                return;
            }
            if (isNaN(Gold) || isNaN(Money) || isNaN(GiftToken)) {
                msgbox.html("Xu, Vàng, Lễ kim phải là số nguyên hợp lệ!");
                return;
            }
            if (Gold === 0 && Money === 0 && GiftToken === 0) {
                msgbox.html("Hãy nhập ít nhất một loại tiền lớn hơn 0!");
                return;
            }
            msgbox.html('<img src="../Images/uber-loading.gif"/>');
            jQuery.ajax({
                type: "POST",
                url: "mainRequest.ashx/SendMoney",
                data: JSON.stringify({ UserName: UserName, Gold: Gold, Money: Money, GiftToken: GiftToken }),
                contentType: "application/json; charset=utf-8",
                dataType: "json",
                success: function (message) {
                    rememberReceiver(UserName);
                    $("#TxtGold").val("");
                    $("#TxtMoney").val("");
                    $("#TxtGiftToken").val("");
                    msgbox.html(message.d);
                },
                error: function () {
                    msgbox.html("Xu, Vàng, Lễ kim phải là số từ 0-9 (tối đa 2,147,483,647)");
                }
            });
        }

        function show_Sendmail() {
            $("#divSendMail").show();
            $("#divSendMoney").hide();
            $("#tabBtnItems").addClass("active");
            $("#tabBtnMoney").removeClass("active");
        }

        function show_SendMoney() {
            $("#divSendMail").hide();
            $("#divSendMoney").show();
            $("#tabBtnMoney").addClass("active");
            $("#tabBtnItems").removeClass("active");
            $("#TxtUserMoney").focus();
        }

        function setSlotOptions(slot, html) {
            var m = /ItemsInfo\.(\d+)\.(\d+)\.(\d+)\.(\d+)\.(\d+)\.(\d+)/.exec(html) || [null, 0, 0, 0, 0, 0, 0];
            var fields = ["Valid", "Streng", "Attack", "Defend", "Agility", "Luck"];
            for (var i = 0; i < fields.length; i++) {
                $("#Hidden" + fields[i] + slot).val(m[i + 1]);
            }
        }

        function showSlotOptions(slot) {
            $("#SelectValid").val($("#HiddenValid" + slot).val());
            $("#SelectStr").val($("#HiddenStreng" + slot).val());
            var comp = [$("#HiddenAttack" + slot).val(), $("#HiddenDefend" + slot).val(), $("#HiddenAgility" + slot).val(), $("#HiddenLuck" + slot).val()];
            var same = comp[0] == comp[1] && comp[0] == comp[2] && comp[0] == comp[3];
            if (same && $("#SelectComp option[value='" + comp[0] + "']").length) {
                $("#SelectComp").val(comp[0]);
            } else {
                $("#SelectComp").val("orther");
                $("#Txt_att").val(comp[0]); $("#Txt_def").val(comp[1]); $("#Txt_agi").val(comp[2]); $("#Txt_luc").val(comp[3]);
            }
            if (typeof call_option == "function") { call_option(); }
        }

        function rememberReceiver(name) {
            try { localStorage.setItem("GameAdmin.receiver", name); } catch (e) { }
            $("#TxtUserName").val(name);
            $("#TxtUserMoney").val(name);
        }

        $(function () {
            var name = null;
            try { name = localStorage.getItem("GameAdmin.receiver"); } catch (e) { }
            if (name) {
                $("#TxtUserName").val(name);
                $("#TxtUserMoney").val(name);
            }
            // Highlight selected category in sidebar
            $("#NavigationMenu2 a").live("click", function () {
                $("#NavigationMenu2 a").removeClass("cat-active");
                $(this).addClass("cat-active");
            });
            $("#NavigationMenu2 a").first().addClass("cat-active");
            $("#inputTemplateID").keypress(function (e) {
                if (e.keyCode == 13) { validate(); return false; }
            });
        });
    </script>
</asp:Content>

<asp:Content ID="Content2" ContentPlaceHolderID="MainContent" runat="server">
    <div id="custom_ItemsContent" style="display:none;"></div>

    <div class="send-shell">
        <div class="subtab-bar">
            <div class="subtabs">
                <button type="button" id="tabBtnItems" class="subtab-btn active" onclick="show_Sendmail();">&#127873; Gửi Vật Phẩm (Items)</button>
                <button type="button" id="tabBtnMoney" class="subtab-btn" onclick="show_SendMoney();">&#128176; Gửi Xu / Vàng / Lễ kim</button>
            </div>
            <div class="quick-search">
                <input name="inputTemplateID" id="inputTemplateID" type="text" placeholder="Tra cứu ID vật phẩm..." />
                <button type="button" class="btn-search" onclick="validate();">Tìm ID</button>
            </div>
        </div>

        <!-- TAB 1: Gửi Vật Phẩm -->
        <div id="divSendMail">
            <div class="mail-grid">
                <!-- Left Column: Mail Form + 5 Attachment Slots -->
                <div class="panel-card">
                    <div class="card-head">
                        <span class="card-title">&#9993; Thông tin thư gửi</span>
                        <span class="card-badge">Tối đa 5 vật phẩm / thư</span>
                    </div>

                    <div class="form-split">
                        <div class="form-row">
                            <label for="TxtUserName">Tài khoản / Tên nhân vật / ID</label>
                            <input id="TxtUserName" type="text" placeholder="vd. test123" />
                        </div>
                        <div class="form-row">
                            <label for="SelectBind">Trạng thái khóa</label>
                            <select id="SelectBind" name="D1">
                                <option value="true">Khóa</option>
                                <option value="false">Không khóa</option>
                            </select>
                        </div>
                    </div>

                    <div class="form-row">
                        <label for="TxtTitle">Tiêu đề thư</label>
                        <input id="TxtTitle" type="text" placeholder="vd. Quà tặng từ GM" />
                    </div>

                    <div class="form-row">
                        <label for="TextArea1">Nội dung <span style="color:#64748b;font-weight:400;">(có thể bỏ trống)</span></label>
                        <textarea id="TextArea1" name="S1" placeholder="Lời nhắn kèm theo thư..."></textarea>
                    </div>

                    <div class="tip-banner">
                        &#10024; Vật phẩm mặc định là <strong>vĩnh cửu</strong> &amp; hợp thành tối đa. Bấm <strong>Tùy chọn</strong> ở từng ô để chỉnh cường hóa, chỉ số, thời hạn.
                    </div>

                    <div class="slots-grid">
                        <div class="slot-card">
                            <div id="td_item1" class="slot-preview"><span class="slot-empty">Trống #1</span></div>
                            <div class="slot-actions">
                                <button type="button" class="slot-btn opt" onclick="custom_Items(1, 'customItems');">Tùy chọn</button>
                                <button type="button" class="slot-btn del" onclick="del_ItemsAtt(1);">Xóa</button>
                            </div>
                        </div>
                        <div class="slot-card">
                            <div id="td_item2" class="slot-preview"><span class="slot-empty">Trống #2</span></div>
                            <div class="slot-actions">
                                <button type="button" class="slot-btn opt" onclick="custom_Items(2, 'customItems');">Tùy chọn</button>
                                <button type="button" class="slot-btn del" onclick="del_ItemsAtt(2);">Xóa</button>
                            </div>
                        </div>
                        <div class="slot-card">
                            <div id="td_item3" class="slot-preview"><span class="slot-empty">Trống #3</span></div>
                            <div class="slot-actions">
                                <button type="button" class="slot-btn opt" onclick="custom_Items(3, 'customItems');">Tùy chọn</button>
                                <button type="button" class="slot-btn del" onclick="del_ItemsAtt(3);">Xóa</button>
                            </div>
                        </div>
                        <div class="slot-card">
                            <div id="td_item4" class="slot-preview"><span class="slot-empty">Trống #4</span></div>
                            <div class="slot-actions">
                                <button type="button" class="slot-btn opt" onclick="custom_Items(4, 'customItems');">Tùy chọn</button>
                                <button type="button" class="slot-btn del" onclick="del_ItemsAtt(4);">Xóa</button>
                            </div>
                        </div>
                        <div class="slot-card">
                            <div id="td_item5" class="slot-preview"><span class="slot-empty">Trống #5</span></div>
                            <div class="slot-actions">
                                <button type="button" class="slot-btn opt" onclick="custom_Items(5, 'customItems');">Tùy chọn</button>
                                <button type="button" class="slot-btn del" onclick="del_ItemsAtt(5);">Xóa</button>
                            </div>
                        </div>
                        <div class="slot-send-box">
                            <input onclick="call_SendMail();" id="Button1" type="button" value="Gửi Mail" class="btn-send-mail" />
                            <button type="button" class="btn-clear-form" onclick="clearForm();">Làm mới ô</button>
                        </div>
                    </div>
                </div>

                <!-- Right Column: Item Catalog + Categories -->
                <div class="panel-card">
                    <div class="card-head">
                        <span class="card-title">&#127918; Kho Vật Phẩm</span>
                        <span class="card-badge">Click ảnh để thêm nhanh vào ô đính kèm</span>
                    </div>
                    <div class="catalog-body">
                        <div>
                            <div id="list_Items"></div>
                            <div id="show_smartpaginator"></div>
                        </div>
                        <div class="cat-sidebar">
                            <asp:Label ID="ShowLoadMenu" runat="server" Text="" />
                        </div>
                    </div>
                </div>
            </div>
        </div>

        <!-- TAB 2: Gửi Xu / Vàng / Lễ kim -->
        <div id="divSendMoney" class="money-wrap">
            <div class="panel-card">
                <div class="card-head">
                    <span class="card-title">&#128176; Chuyển Xu, Vàng &amp; Lễ kim</span>
                    <span class="card-badge">Tối đa 999,999,999</span>
                </div>

                <div class="form-row">
                    <label for="TxtUserMoney">Tài khoản / Tên nhân vật / ID</label>
                    <input id="TxtUserMoney" type="text" placeholder="vd. test123" />
                </div>

                <div class="money-grid">
                    <div class="form-row">
                        <label for="TxtMoney">Xu (Money)</label>
                        <input id="TxtMoney" value="" type="text" placeholder="0" />
                    </div>
                    <div class="form-row">
                        <label for="TxtGold">Vàng (Gold)</label>
                        <input id="TxtGold" value="" type="text" placeholder="0" />
                    </div>
                    <div class="form-row">
                        <label for="TxtGiftToken">Lễ kim (GiftToken)</label>
                        <input id="TxtGiftToken" value="" type="text" placeholder="0" />
                    </div>
                </div>

                <div class="preset-row">
                    <span class="preset-label">Điền nhanh cả 3:</span>
                    <button type="button" class="preset-chip" onclick="fillMoneyPreset(100000)">+100K</button>
                    <button type="button" class="preset-chip" onclick="fillMoneyPreset(1000000)">+1M</button>
                    <button type="button" class="preset-chip" onclick="fillMoneyPreset(10000000)">+10M</button>
                    <button type="button" class="preset-chip" onclick="fillMoneyPreset(999999999)">+999M</button>
                </div>

                <input id="TxtSend" onclick="call_sendMoney();" class="btn-send-money" value="Gửi Tiền Ngay" type="button" />
            </div>
        </div>
    </div>

    <script type="text/javascript">
        loading_ItemIcon(1, 1, true);
    </script>
</asp:Content>
