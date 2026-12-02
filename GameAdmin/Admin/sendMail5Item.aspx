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

        /* Dynamic Attachment Slots + Send CTA */
        .slots-grid {
            display: grid;
            grid-template-columns: repeat(3, 1fr);
            gap: 10px;
            max-height: 290px;
            overflow-y: auto;
            padding-right: 4px;
            margin-bottom: 12px;
        }

        .slots-grid::-webkit-scrollbar {
            width: 6px;
        }
        .slots-grid::-webkit-scrollbar-thumb {
            background: rgba(148, 163, 184, 0.32);
            border-radius: 999px;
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
            position: relative;
            height: 84px;
            display: flex;
            align-items: center;
            justify-content: center;
            background: radial-gradient(circle at center, rgba(251, 191, 36, 0.08), rgba(2, 6, 23, 0.7));
            padding: 6px;
            text-align: center;
        }

        .slot-count-badge {
            position: absolute;
            bottom: 4px;
            right: 6px;
            font-size: 10.5px;
            font-weight: 800;
            color: #fde68a;
            background: rgba(2, 6, 23, 0.88);
            border: 1px solid rgba(251, 191, 36, 0.45);
            padding: 1px 6px;
            border-radius: 6px;
            pointer-events: none;
        }

        .count-presets {
            display: flex;
            align-items: center;
            justify-content: center;
            flex-wrap: wrap;
            gap: 6px;
            margin-bottom: 12px;
        }

        .count-preset-btn {
            border: 1px solid rgba(251, 191, 36, 0.4);
            background: rgba(251, 191, 36, 0.12);
            color: #fde68a;
            font-family: inherit;
            font-size: 11.5px;
            font-weight: 700;
            padding: 4px 9px;
            border-radius: 999px;
            cursor: pointer;
        }

        .count-preset-btn:hover {
            background: #fbbf24;
            color: #1c1000;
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

        .slot-send-bar {
            display: grid;
            grid-template-columns: 1fr auto;
            gap: 10px;
            align-items: stretch;
            padding: 10px;
            border-radius: 14px;
            background: linear-gradient(145deg, rgba(251, 191, 36, 0.14), rgba(16, 185, 129, 0.1));
            border: 1px dashed rgba(251, 191, 36, 0.45);
        }

        #Button1.btn-send-mail {
            width: 100%;
            height: 44px;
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
            padding: 0 14px;
            border-radius: 10px;
            border: 1px solid rgba(148, 163, 184, 0.28);
            background: rgba(15, 23, 42, 0.78);
            color: #cbd5e1;
            font-size: 12px;
            font-weight: 700;
            cursor: pointer;
            white-space: nowrap;
        }

        .btn-clear-form:hover {
            color: #fff;
            border-color: rgba(248, 250, 252, 0.45);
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

        #list_Items table td,
        #list_Items table td.item-tile {
            width: 96px;
            height: 96px;
            background: rgba(2, 6, 23, 0.72) !important;
            border: 1px solid rgba(148, 163, 184, 0.2) !important;
            border-radius: 12px;
            padding: 4px;
            text-align: center;
            transition: all 0.18s ease;
            cursor: pointer;
        }

        #list_Items table td:hover,
        #list_Items table td.item-tile:hover {
            border-color: #fbbf24 !important;
            background: rgba(251, 191, 36, 0.16) !important;
            transform: translateY(-2px);
            box-shadow: 0 8px 20px rgba(251, 191, 36, 0.18);
        }

        #list_Items table td.item-disabled,
        #list_Items table td.item-disabled:hover {
            border-color: rgba(244, 63, 94, 0.35) !important;
            background: rgba(15, 23, 42, 0.55) !important;
            transform: none !important;
            box-shadow: none !important;
            cursor: not-allowed !important;
        }

        .item-disabled-wrap {
            position: relative;
            width: 100%;
            height: 100%;
        }

        .item-disabled-badge {
            position: absolute;
            left: 50%;
            bottom: 2px;
            transform: translateX(-50%);
            white-space: nowrap;
            font-size: 9.5px;
            font-weight: 800;
            color: #fecdd3;
            background: rgba(159, 18, 57, 0.88);
            border: 1px solid rgba(251, 113, 133, 0.55);
            border-radius: 6px;
            padding: 1px 5px;
            pointer-events: none;
        }

        /* Quick Actions — Top-Notch Packs */
        .qa-card {
            background: linear-gradient(135deg, rgba(15, 23, 42, 0.85) 0%, rgba(30, 41, 59, 0.55) 100%);
            border: 1px solid rgba(251, 191, 36, 0.34);
            border-radius: 18px;
            padding: 15px 18px 16px;
            box-shadow: 0 12px 32px rgba(0, 0, 0, 0.32), inset 0 1px 0 rgba(255, 255, 255, 0.06);
        }

        .qa-head {
            display: flex;
            align-items: center;
            justify-content: space-between;
            flex-wrap: wrap;
            gap: 10px;
            margin-bottom: 12px;
        }

        .qa-title {
            font-size: 14.5px;
            font-weight: 800;
            color: #fde68a;
            display: inline-flex;
            align-items: center;
            gap: 8px;
        }

        .qa-mode {
            display: inline-flex;
            align-items: center;
            gap: 8px;
            padding: 5px 12px;
            border-radius: 999px;
            background: rgba(2, 6, 23, 0.65);
            border: 1px solid rgba(52, 211, 153, 0.35);
            font-size: 12px;
            font-weight: 600;
            color: #a7f3d0;
            cursor: pointer;
            user-select: none;
        }

        .qa-mode input {
            accent-color: #10b981;
            width: 15px;
            height: 15px;
            cursor: pointer;
        }

        .qa-grid {
            display: grid;
            grid-template-columns: repeat(4, minmax(0, 1fr));
            gap: 10px;
        }

        .qa-btn {
            display: flex;
            flex-direction: column;
            align-items: flex-start;
            gap: 3px;
            padding: 10px 12px;
            border-radius: 12px;
            border: 1px solid rgba(148, 163, 184, 0.22);
            background: rgba(2, 6, 23, 0.62);
            color: #f8fafc;
            font-family: inherit;
            text-align: left;
            cursor: pointer;
            transition: all 0.18s ease;
        }

        .qa-btn:hover {
            border-color: #fbbf24;
            background: linear-gradient(135deg, rgba(251, 191, 36, 0.16), rgba(16, 185, 129, 0.12));
            transform: translateY(-2px);
            box-shadow: 0 8px 20px rgba(251, 191, 36, 0.18);
        }

        .qa-btn-name {
            font-size: 12.5px;
            font-weight: 800;
            color: #fef08a;
            line-height: 1.3;
        }

        .qa-btn-desc {
            font-size: 11px;
            color: #94a3b8;
            line-height: 1.35;
        }

        @media (max-width: 1020px) {
            .qa-grid {
                grid-template-columns: repeat(2, minmax(0, 1fr));
            }
        }

        @media (max-width: 560px) {
            .qa-grid {
                grid-template-columns: 1fr;
            }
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

        #NavigationMenu2 ul.level1 li:first-child a {
            border-color: rgba(251, 191, 36, 0.45) !important;
            color: #fde68a !important;
            background: rgba(251, 191, 36, 0.1) !important;
            font-weight: 800 !important;
        }

        #NavigationMenu2 ul.level1 li a.cat-active {
            background: linear-gradient(135deg, #fde68a 0%, #f59e0b 100%) !important;
            border-color: transparent !important;
            color: #1c1000 !important;
            font-weight: 800 !important;
        }

        /* Catalog Filter Bar (Top-Notch sub-filters, Đạo cụ Event filters, Name/ID search) */
        .catalog-toolbar {
            display: flex;
            flex-direction: column;
            gap: 8px;
            margin-bottom: 10px;
        }

        .catalog-search-row {
            display: flex;
            align-items: center;
            gap: 8px;
        }

        .catalog-search-row input[type="text"] {
            flex: 1;
            height: 34px;
            font-size: 12.5px;
            padding: 0 11px;
        }

        .btn-filter-clear {
            height: 34px;
            padding: 0 11px;
            border-radius: 9px;
            border: 1px solid rgba(148, 163, 184, 0.25);
            background: rgba(30, 41, 59, 0.75);
            color: #cbd5e1;
            font-family: inherit;
            font-size: 12px;
            font-weight: 700;
            cursor: pointer;
            transition: all 0.16s ease;
        }

        .btn-filter-clear:hover {
            border-color: rgba(251, 191, 36, 0.55);
            color: #fde68a;
        }

        .filter-pills {
            display: flex;
            flex-wrap: wrap;
            gap: 6px;
        }

        .filter-pill {
            border: 1px solid rgba(148, 163, 184, 0.24);
            background: rgba(15, 23, 42, 0.78);
            color: #cbd5e1;
            font-family: inherit;
            font-size: 11.5px;
            font-weight: 700;
            padding: 5px 10px;
            border-radius: 999px;
            cursor: pointer;
            transition: all 0.16s ease;
            white-space: nowrap;
        }

        .filter-pill:hover {
            border-color: rgba(251, 191, 36, 0.55);
            color: #fff;
            background: rgba(251, 191, 36, 0.14);
        }

        .filter-pill.active {
            background: linear-gradient(135deg, #fde68a 0%, #f59e0b 100%);
            border-color: transparent;
            color: #1c1000;
            box-shadow: 0 4px 12px rgba(245, 158, 11, 0.32);
        }

        .filter-pill.pill-event {
            border-color: rgba(244, 114, 182, 0.4);
            color: #fbcfe8;
        }

        .filter-pill.pill-event.active {
            background: linear-gradient(135deg, #f9a8d4 0%, #ec4899 100%);
            color: #2b0718;
            box-shadow: 0 4px 12px rgba(236, 72, 153, 0.35);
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

        var MAX_MAIL_SLOTS = 50;
        var MAX_STACKABLE_COUNT = 99999;
        var totalSlots = 5;
        var slotMaxCounts = {};

        function ensureSlot(s) {
            if (s <= totalSlots && $("#td_item" + s).length) {
                return;
            }
            for (var i = totalSlots + 1; i <= s; i++) {
                if (!$("#HiddenItem" + i).length) {
                    var h = '<input id="HiddenItem' + i + '" value="" type="hidden" />'
                        + '<input id="HiddenCount' + i + '" value="1" type="hidden" />'
                        + '<input id="HiddenValid' + i + '" value="0" type="hidden" />'
                        + '<input id="HiddenStreng' + i + '" value="0" type="hidden" />'
                        + '<input id="HiddenAttack' + i + '" value="0" type="hidden" />'
                        + '<input id="HiddenDefend' + i + '" value="0" type="hidden" />'
                        + '<input id="HiddenAgility' + i + '" value="0" type="hidden" />'
                        + '<input id="HiddenLuck' + i + '" value="0" type="hidden" />';
                    $("#dynamicSlotInputs").append(h);
                }
                if (!$("#td_item" + i).length) {
                    var card = '<div class="slot-card" data-slot="' + i + '">'
                        + '<div id="td_item' + i + '" class="slot-preview"><span class="slot-empty">Trống #' + i + '</span></div>'
                        + '<div class="slot-actions">'
                        + '<button type="button" class="slot-btn opt" onclick="custom_Items(' + i + ', \'customItems\');">Tùy chọn</button>'
                        + '<button type="button" class="slot-btn del" onclick="del_ItemsAtt(' + i + ');">Xóa</button>'
                        + '</div></div>';
                    $("#slotsGrid").append(card);
                }
            }
            if (s > totalSlots) {
                totalSlots = s;
            }
        }

        function renderSlotCountBadge(slot) {
            var box = $("#td_item" + slot);
            box.find(".slot-count-badge").remove();
            var cnt = parseInt($("#HiddenCount" + slot).val(), 10) || 1;
            if ($("#HiddenItem" + slot).val() !== "" && cnt > 1) {
                box.append('<span class="slot-count-badge">x' + cnt.toLocaleString("en-US") + '</span>');
            }
        }

        function updateSlotSummary() {
            var filled = 0;
            var totalStacks = 0;
            for (var s = 1; s <= totalSlots; s++) {
                if ($("#HiddenItem" + s).val() !== "") {
                    filled++;
                    var cnt = parseInt($("#HiddenCount" + s).val(), 10) || 1;
                    var perMax = slotMaxCounts[s] || 1;
                    totalStacks += Math.ceil(cnt / Math.max(1, perMax));
                }
            }
            var mails = totalStacks > 0 ? Math.ceil(totalStacks / 5) : 0;
            var text = filled === 0
                ? "Tối đa " + MAX_MAIL_SLOTS + " ô · tự tách 5/thư"
                : filled + " ô (" + totalStacks + " stack → " + mails + " thư)";
            $("#slotSummaryBadge").text(text);
        }

        window.onSlotDeleted = function (slotIDs) {
            $("#HiddenCount" + slotIDs).val("1");
            delete slotMaxCounts[slotIDs];
            // Trim trailing empty slots beyond #5
            while (totalSlots > 5 && $("#HiddenItem" + totalSlots).val() === "") {
                $('#slotsGrid .slot-card[data-slot="' + totalSlots + '"]').remove();
                $("#HiddenItem" + totalSlots + ",#HiddenCount" + totalSlots + ",#HiddenValid" + totalSlots
                    + ",#HiddenStreng" + totalSlots + ",#HiddenAttack" + totalSlots + ",#HiddenDefend" + totalSlots
                    + ",#HiddenAgility" + totalSlots + ",#HiddenLuck" + totalSlots).remove();
                totalSlots--;
            }
            updateSlotSummary();
        };

        function call_checkcount(allowedMax, getIDs) {
            var raw = $.trim($("#TxtCount").val());
            var maxmincount = parseInt(raw, 10);
            var HiddenCount = $("#HiddenCount" + getIDs);
            if (raw == '' || isNaN(maxmincount)) {
                $("#miniPanelContent").html("Bạn phải nhập một số hợp lệ từ 1 đến " + allowedMax.toLocaleString("en-US") + "!");
                tb_showMiniPanel();
                return false;
            }
            if (maxmincount < 1) {
                $("#miniPanelContent").html("Số lượng nhỏ nhất là 1.");
                tb_showMiniPanel();
            } else if (maxmincount > allowedMax) {
                $("#miniPanelContent").html("Số lượng lớn nhất cho vật phẩm này là " + allowedMax.toLocaleString("en-US") + ".");
                tb_showMiniPanel();
            } else {
                hide_printTBCount();
                HiddenCount.val(maxmincount);
                renderSlotCountBadge(getIDs);
                updateSlotSummary();
            }
        }

        function setCountPreset(val) {
            $("#TxtCount").val(val).focus().select();
        }

        function printTBCount(perStackMax, getIDs) {
            var allowedMax = Math.min(MAX_STACKABLE_COUNT, perStackMax * 100);
            var presets = [999, 9999, 50000, 99999];
            var presetHtml = '<div class="count-presets">';
            for (var i = 0; i < presets.length; i++) {
                if (presets[i] <= allowedMax) {
                    presetHtml += '<button type="button" class="count-preset-btn" onclick="setCountPreset(' + presets[i] + ');">x' + presets[i].toLocaleString("en-US") + '</button>';
                }
            }
            if (allowedMax > 1 && $.inArray(allowedMax, presets) === -1) {
                presetHtml += '<button type="button" class="count-preset-btn" onclick="setCountPreset(' + allowedMax + ');">Max (' + allowedMax.toLocaleString("en-US") + ')</button>';
            }
            presetHtml += '</div>';

            var container = '<div id="get_count">'
                + '<div style="font-weight:800;color:#fde68a;margin-bottom:6px;text-align:center;">Nhập số lượng vật phẩm</div>'
                + '<div style="font-size:11.5px;color:#94a3b8;text-align:center;margin-bottom:10px;">Max/ô trong game: ' + perStackMax.toLocaleString("en-US") + ' · vượt mức sẽ tự tách nhiều stack &amp; thư</div>'
                + '<div style="display:flex;align-items:center;justify-content:center;gap:10px;margin-bottom:10px;">'
                + '<label for="TxtCount" style="color:#cbd5e1;font-weight:600;">Số lượng (1-' + allowedMax.toLocaleString("en-US") + '):</label>'
                + '<input id="TxtCount" style="width:105px;text-align:center;" value="1" type="text" onkeydown="if(event.keyCode===13){event.preventDefault();call_checkcount(' + allowedMax + ', ' + getIDs + ');return false;}" />'
                + '</div>'
                + presetHtml
                + '<div style="display:flex;align-items:center;justify-content:center;gap:8px;">'
                + '<input id="Bt_checkcount" onclick="call_checkcount(' + allowedMax + ', ' + getIDs + ');" type="button" value="Xác nhận" />'
                + '<input onclick="hide_printTBCount();" type="button" value="Đóng (x1)" style="background:rgba(30,41,59,0.85);color:#cbd5e1;border:1px solid rgba(148,163,184,0.3);" />'
                + '</div></div>';
            $("#printTBCount").html(container);
            show_printTBCount();
            setTimeout(function () { $("#TxtCount").focus().select(); }, 50);
        }

        function call_addItems(GoodIDs, count) {
            var targetSlot = 0;
            for (var s = 1; s <= totalSlots; s++) {
                if ($("#HiddenItem" + s).val() == "") {
                    targetSlot = s;
                    break;
                }
            }
            if (targetSlot === 0) {
                if (totalSlots >= MAX_MAIL_SLOTS) {
                    $("#miniPanelContent").html("Đã đạt tối đa " + MAX_MAIL_SLOTS + " ô đính kèm cho 1 lần gửi! Hãy bấm Gửi Mail trước.");
                    tb_showMiniPanel();
                    return;
                }
                targetSlot = totalSlots + 1;
                ensureSlot(targetSlot);
            }

            $("#HiddenItem" + targetSlot).val(GoodIDs);
            $("#HiddenCount" + targetSlot).val("1");
            slotMaxCounts[targetSlot] = Math.max(1, count || 1);
            var msgbox = $("#td_item" + targetSlot);
            updateSlotSummary();

            if (count > 1) {
                printTBCount(count, targetSlot);
            }

            msgbox.html('<img src="../Images/uber-loading.gif"/>');
            jQuery.ajax({
                type: "POST",
                url: "mainRequest.ashx/AddItemsMail",
                data: "{GoodIDs:" + GoodIDs + ",Keys:'default',isPopup:1}",
                contentType: "application/json; charset=utf-8",
                dataType: "json",
                success: function (message) {
                    msgbox.html(message.d);
                    setSlotOptions(targetSlot, message.d);
                    renderSlotCountBadge(targetSlot);
                    updateSlotSummary();
                },
                error: function (errormessage) {
                    msgbox.html(errormessage.responseText);
                }
            });
            var gridEl = document.getElementById("slotsGrid");
            if (gridEl && targetSlot > 5) {
                gridEl.scrollTop = gridEl.scrollHeight;
            }
        }

        function clearForm() {
            var currentUser = $("#TxtUserName").val();
            $('#mainForm').resetForm();
            $("#TextArea1").val("");
            $("#TxtTitle").val("");
            $("#TxtUserName").val(currentUser);
            for (var s = totalSlots; s >= 1; s--) {
                $("#HiddenCount" + s).val("1");
                $("#HiddenValid" + s).val("0");
                $("#HiddenStreng" + s).val("0");
                $("#HiddenAttack" + s).val("0");
                $("#HiddenDefend" + s).val("0");
                $("#HiddenAgility" + s).val("0");
                $("#HiddenLuck" + s).val("0");
                del_ItemsAtt(s);
            }
            slotMaxCounts = {};
            updateSlotSummary();
        }

        function call_SendMail() {
            var selectedBind = $("#SelectBind option:selected").val();
            var TxtContent = $("#TextArea1").val();
            var TxtUserName = $.trim($("#TxtUserName").val());
            var TxtTitle = $("#TxtTitle").val();
            var MainParam = "";
            var hasAny = false;
            for (var s = 1; s <= totalSlots; s++) {
                var itemVal = $("#HiddenItem" + s).val();
                if (itemVal) {
                    hasAny = true;
                    MainParam += itemVal + ",";
                    MainParam += ($("#HiddenCount" + s).val() || "1") + ",";
                    MainParam += ($("#HiddenValid" + s).val() || "0") + ",";
                    MainParam += ($("#HiddenStreng" + s).val() || "0") + ",";
                    MainParam += ($("#HiddenAttack" + s).val() || "0") + ",";
                    MainParam += ($("#HiddenDefend" + s).val() || "0") + ",";
                    MainParam += ($("#HiddenAgility" + s).val() || "0") + ",";
                    MainParam += ($("#HiddenLuck" + s).val() || "0") + ",";
                    MainParam += selectedBind + "|";
                }
            }
            if (!hasAny) {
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

        // Curated Top-Notch Item Packs (verified against Project_Game34.Shop_Goods)
        // Each item: { id, count, valid, str, comp } (comp applies to Attack/Defend/Agility/Luck)
        var TOP_PACKS = {
            weapons: {
                title: "Quà Top: Bộ Vũ Khí Legend (+12)",
                content: "Bộ 5 vũ khí mạnh nhất server (+12, Full hợp thành 50, vĩnh cửu).",
                items: [
                    { id: 71424, count: 1, valid: 0, str: 12, comp: 50 }, // Thần Khí - Băng Vương Côn
                    { id: 71964, count: 1, valid: 0, str: 12, comp: 50 }, // LEGEND-Thánh Kiếm Theia
                    { id: 71944, count: 1, valid: 0, str: 12, comp: 50 }, // LEGEND-Thương Cổ
                    { id: 72244, count: 1, valid: 0, str: 12, comp: 50 }, // LEGEND-Rìu Thần
                    { id: 72224, count: 1, valid: 0, str: 12, comp: 50 }  // LEGEND-Hoa Tuyết
                ]
            },
            jewelry: {
                title: "Quà Top: Bộ Trang Sức 13 Tuổi +10",
                content: "2 Vòng Tay 13 Tuổi +10, 2 Nhẫn 13 Tuổi +10 và Dây Chuyền 13 Tuổi.",
                items: [
                    { id: 85384, count: 1, valid: 0, str: 0, comp: 50 },  // Vòng Tay 13 Tuổi +10
                    { id: 85384, count: 1, valid: 0, str: 0, comp: 50 },  // Vòng Tay 13 Tuổi +10
                    { id: 95384, count: 1, valid: 0, str: 0, comp: 50 },  // Nhẫn 13 Tuổi +10
                    { id: 95384, count: 1, valid: 0, str: 0, comp: 50 },  // Nhẫn 13 Tuổi +10
                    { id: 14056, count: 1, valid: 0, str: 0, comp: 0 }    // Dây Chuyền 13 Tuổi
                ]
            },
            offhand: {
                title: "Quà Top: Vũ Khí Phụ, Cánh & Huy Chương",
                content: "LEGEND-Thiên Sứ Ban Phúc (+12), SUPER-Khiên Chống Dịch (+12), Cánh Cát Bụi, Huy Chương Thủ Lĩnh & Set Thánh Gióng.",
                items: [
                    { id: 17017, count: 1, valid: 0, str: 12, comp: 0 },  // LEGEND-Thiên Sứ Ban Phúc
                    { id: 17023, count: 1, valid: 0, str: 12, comp: 0 },  // SUPER-Khiên Chống Dịch
                    { id: 15154, count: 1, valid: 0, str: 0, comp: 0 },   // Cánh Cát Bụi
                    { id: 50505, count: 1, valid: 0, str: 0, comp: 0 },   // Huy Chương Thủ Lĩnh
                    { id: 13861, count: 1, valid: 0, str: 0, comp: 0 }    // Set Thánh Gióng
                ]
            },
            armor: {
                title: "Quà Top: Áo & Nón Top-Notch (+12 Full)",
                content: "Nón Vua Thủ Vệ (+12 Full 50) & Hoàng Kim Thần Long Giáp (+12 Full 50) cho cả Nam và Nữ, kèm 999 Châu báu chúc phúc thuộc tính.",
                items: [
                    { id: 1761, count: 1, valid: 0, str: 12, comp: 50 },  // Vua Thủ Vệ (Nam)
                    { id: 5527, count: 1, valid: 0, str: 12, comp: 50 },  // Hoàng Kim Thần Long Giáp (Nam)
                    { id: 1861, count: 1, valid: 0, str: 12, comp: 50 },  // Vua Thủ Vệ (Nữ)
                    { id: 5627, count: 1, valid: 0, str: 12, comp: 50 },  // Hoàng Kim Thần Long Giáp (Nữ)
                    { id: 11562, count: 999, valid: 0, str: 0, comp: 0 }  // Châu báu chúc phúc thuộc tính
                ]
            },
            drillsAll: {
                title: "Quà Top: Full Mũi Khoan Cấp 1–5 (x999)",
                content: "Trọn bộ Mũi khoan cấp 1, 2, 3, 4, 5 (mỗi loại x999).",
                items: [
                    { id: 11035, count: 999, valid: 0, str: 0, comp: 0 }, // Mũi khoan cấp 1
                    { id: 11036, count: 999, valid: 0, str: 0, comp: 0 }, // Mũi khoan cấp 2
                    { id: 11026, count: 999, valid: 0, str: 0, comp: 0 }, // Mũi khoan cấp 3
                    { id: 11027, count: 999, valid: 0, str: 0, comp: 0 }, // Mũi khoan cấp 4
                    { id: 11034, count: 999, valid: 0, str: 0, comp: 0 }  // Mũi khoan cấp 5
                ]
            },
            enhance: {
                title: "Quà Top: Combo Đá Cường Hóa & Tăng Bậc",
                content: "Đá cường hóa 5, Bùa may mắn 100%, Đá tăng bậc và Châu báu chúc phúc Công/Thủ (x999).",
                items: [
                    { id: 11024, count: 999, valid: 0, str: 0, comp: 0 }, // Đá cường hóa 5
                    { id: 11028, count: 999, valid: 0, str: 0, comp: 0 }, // Bùa may mắn 100%
                    { id: 11150, count: 999, valid: 0, str: 0, comp: 0 }, // Đá tăng bậc
                    { id: 11560, count: 999, valid: 0, str: 0, comp: 0 }, // Châu báu chúc phúc công kích
                    { id: 11561, count: 999, valid: 0, str: 0, comp: 0 }  // Châu báu chúc phúc phòng ngự
                ]
            },
            drills: {
                title: "Quà Top: Chúc Phúc TT, Tiềm Năng & Chiến Hồn",
                content: "Châu báu chúc phúc thuộc tính, Nguồn sức mạnh, Chiến hồn đơn, Đá tím & Đá Manh Hóa (x999).",
                items: [
                    { id: 11562, count: 999, valid: 0, str: 0, comp: 0 },  // Châu báu chúc phúc thuộc tính
                    { id: 11689, count: 999, valid: 0, str: 0, comp: 0 },  // Nguồn sức mạnh
                    { id: 100100, count: 999, valid: 0, str: 0, comp: 0 }, // Chiến hồn đơn
                    { id: 11160, count: 999, valid: 0, str: 0, comp: 0 },  // Đá tím
                    { id: 201567, count: 999, valid: 0, str: 0, comp: 0 }  // Đá Manh Hóa
                ]
            },
            cardsAll: {
                title: "Quà: Full Bộ Thẻ Bài (49 thẻ)",
                content: "Đủ 49 thẻ bài: Huyệt Ma Kiến, Vương Thành Gà, Bộ Lạc, Pháo Đài, Goblin, Đấu Trường Gà, Vòng Xoáy Thời Gian, Dũng Sĩ Thi Đấu...",
                items: [
                    { id: 314101, count: 1, valid: 0, str: 0, comp: 0 },
                    { id: 314102, count: 1, valid: 0, str: 0, comp: 0 },
                    { id: 314103, count: 1, valid: 0, str: 0, comp: 0 },
                    { id: 314104, count: 1, valid: 0, str: 0, comp: 0 },
                    { id: 314105, count: 1, valid: 0, str: 0, comp: 0 },
                    { id: 314106, count: 1, valid: 0, str: 0, comp: 0 },
                    { id: 314107, count: 1, valid: 0, str: 0, comp: 0 },
                    { id: 314108, count: 1, valid: 0, str: 0, comp: 0 },
                    { id: 314109, count: 1, valid: 0, str: 0, comp: 0 },
                    { id: 314110, count: 1, valid: 0, str: 0, comp: 0 },
                    { id: 314111, count: 1, valid: 0, str: 0, comp: 0 },
                    { id: 314112, count: 1, valid: 0, str: 0, comp: 0 },
                    { id: 314113, count: 1, valid: 0, str: 0, comp: 0 },
                    { id: 314114, count: 1, valid: 0, str: 0, comp: 0 },
                    { id: 314115, count: 1, valid: 0, str: 0, comp: 0 },
                    { id: 314116, count: 1, valid: 0, str: 0, comp: 0 },
                    { id: 314117, count: 1, valid: 0, str: 0, comp: 0 },
                    { id: 314118, count: 1, valid: 0, str: 0, comp: 0 },
                    { id: 314119, count: 1, valid: 0, str: 0, comp: 0 },
                    { id: 314120, count: 1, valid: 0, str: 0, comp: 0 },
                    { id: 314121, count: 1, valid: 0, str: 0, comp: 0 },
                    { id: 314122, count: 1, valid: 0, str: 0, comp: 0 },
                    { id: 314123, count: 1, valid: 0, str: 0, comp: 0 },
                    { id: 314124, count: 1, valid: 0, str: 0, comp: 0 },
                    { id: 314125, count: 1, valid: 0, str: 0, comp: 0 },
                    { id: 314126, count: 1, valid: 0, str: 0, comp: 0 },
                    { id: 314127, count: 1, valid: 0, str: 0, comp: 0 },
                    { id: 314128, count: 1, valid: 0, str: 0, comp: 0 },
                    { id: 314129, count: 1, valid: 0, str: 0, comp: 0 },
                    { id: 314130, count: 1, valid: 0, str: 0, comp: 0 },
                    { id: 314131, count: 1, valid: 0, str: 0, comp: 0 },
                    { id: 314132, count: 1, valid: 0, str: 0, comp: 0 },
                    { id: 314133, count: 1, valid: 0, str: 0, comp: 0 },
                    { id: 314134, count: 1, valid: 0, str: 0, comp: 0 },
                    { id: 314135, count: 1, valid: 0, str: 0, comp: 0 },
                    { id: 314136, count: 1, valid: 0, str: 0, comp: 0 },
                    { id: 314137, count: 1, valid: 0, str: 0, comp: 0 },
                    { id: 314138, count: 1, valid: 0, str: 0, comp: 0 },
                    { id: 314139, count: 1, valid: 0, str: 0, comp: 0 },
                    { id: 314140, count: 1, valid: 0, str: 0, comp: 0 },
                    { id: 314141, count: 1, valid: 0, str: 0, comp: 0 },
                    { id: 314142, count: 1, valid: 0, str: 0, comp: 0 },
                    { id: 314143, count: 1, valid: 0, str: 0, comp: 0 },
                    { id: 314144, count: 1, valid: 0, str: 0, comp: 0 },
                    { id: 314145, count: 1, valid: 0, str: 0, comp: 0 },
                    { id: 314146, count: 1, valid: 0, str: 0, comp: 0 },
                    { id: 314147, count: 1, valid: 0, str: 0, comp: 0 },
                    { id: 314148, count: 1, valid: 0, str: 0, comp: 0 },
                    { id: 314149, count: 1, valid: 0, str: 0, comp: 0 }
                ]
            },
            trainWater3: {
                title: "Quà: Nước Tu Luyện Cấp 3 x99,999",
                content: "99,999 Nước tu luyện cấp 3.",
                items: [
                    { id: 40003, count: 99999, valid: 0, str: 0, comp: 0 } // nước tu luyện cấp 3 (MaxCount 9999 -> auto-split)
                ]
            },
            beadsDmg5: {
                title: "Quà Top: 5x S-Châu Báu Sát Thương Lv5",
                content: "5 viên SChâu báu thuộc tính - Sát thương Lv5.",
                items: [
                    { id: 313511, count: 1, valid: 0, str: 0, comp: 0 },
                    { id: 313511, count: 1, valid: 0, str: 0, comp: 0 },
                    { id: 313511, count: 1, valid: 0, str: 0, comp: 0 },
                    { id: 313511, count: 1, valid: 0, str: 0, comp: 0 },
                    { id: 313511, count: 1, valid: 0, str: 0, comp: 0 }
                ]
            },
            beadsGuard5: {
                title: "Quà Top: 5x S-Châu Báu Hộ Giáp Lv5",
                content: "5 viên SChâu báu thuộc tính - Hộ giáp Lv5.",
                items: [
                    { id: 313512, count: 1, valid: 0, str: 0, comp: 0 },
                    { id: 313512, count: 1, valid: 0, str: 0, comp: 0 },
                    { id: 313512, count: 1, valid: 0, str: 0, comp: 0 },
                    { id: 313512, count: 1, valid: 0, str: 0, comp: 0 },
                    { id: 313512, count: 1, valid: 0, str: 0, comp: 0 }
                ]
            },
            beadsAtk: {
                title: "Quà Top: Bộ S-Châu Báu Tấn Công Lv5",
                content: "Xuyên giáp, Bạo kích, Hút máu, Thần báo & Sát thương Lv5.",
                items: [
                    { id: 311525, count: 1, valid: 0, str: 0, comp: 0 },  // S-Xuyên giáp Lv5
                    { id: 311526, count: 1, valid: 0, str: 0, comp: 0 },  // S-Bạo kích Lv5
                    { id: 311527, count: 1, valid: 0, str: 0, comp: 0 },  // S-Hút máu Lv5
                    { id: 311529, count: 1, valid: 0, str: 0, comp: 0 },  // S-Thần báo Lv5
                    { id: 313511, count: 1, valid: 0, str: 0, comp: 0 }   // S-Sát thương Lv5
                ]
            },
            beadsDef: {
                title: "Quà Top: Bộ S-Châu Báu Phòng Thủ Lv5",
                content: "Chống Đào, Hấp thụ, Nộ, Hộ giáp Lv5 & 999 Đá tím.",
                items: [
                    { id: 312512, count: 1, valid: 0, str: 0, comp: 0 },   // S-Chống Đào Lv5
                    { id: 312514, count: 1, valid: 0, str: 0, comp: 0 },   // S-Hấp thụ Lv5
                    { id: 312515, count: 1, valid: 0, str: 0, comp: 0 },   // S-Nộ Lv5
                    { id: 313512, count: 1, valid: 0, str: 0, comp: 0 },   // S-Hộ giáp Lv5
                    { id: 11160, count: 999, valid: 0, str: 0, comp: 0 }   // Đá tím
                ]
            },
            pets: {
                title: "Quà Top: Combo Pet 5 Sao & Nuôi Pet",
                content: "Rồng Băng Giá, Phượng Hoàng Lửa 5 Sao, Huyền Vũ, 999 Đá Manh Hóa & 999 Thức Ăn Cao.",
                items: [
                    { id: 35330101, count: 1, valid: 0, str: 0, comp: 0 }, // Rồng Băng Giá
                    { id: 35300101, count: 1, valid: 0, str: 0, comp: 0 }, // Phượng Hoàng Lửa 5 Sao
                    { id: 35280101, count: 1, valid: 0, str: 0, comp: 0 }, // Huyền Vũ
                    { id: 201567, count: 999, valid: 0, str: 0, comp: 0 }, // Đá Manh Hóa
                    { id: 334103, count: 999, valid: 0, str: 0, comp: 0 }  // Thức Ăn (Cao)
                ]
            }
        };

        function applyTopPack(packKey) {
            var pack = TOP_PACKS[packKey];
            if (!pack) return;
            var instant = $("#chkInstantSend").is(":checked");
            if (instant && $.trim($("#TxtUserName").val()) === "") {
                tb_showMiniPanel();
                $("#miniPanelContent").html("Bạn hãy nhập <strong>Tài khoản nhận</strong> trước khi bật chế độ gửi nhanh 1-click!");
                $("#TxtUserName").focus();
                return;
            }

            clearForm();
            $("#TxtTitle").val(pack.title);
            $("#TextArea1").val(pack.content);

            for (var i = 0; i < pack.items.length && i < MAX_MAIL_SLOTS; i++) {
                (function (slot, item) {
                    ensureSlot(slot);
                    $("#HiddenItem" + slot).val(item.id);
                    $("#HiddenCount" + slot).val(item.count);
                    $("#HiddenValid" + slot).val(item.valid);
                    $("#HiddenStreng" + slot).val(item.str);
                    $("#HiddenAttack" + slot).val(item.comp);
                    $("#HiddenDefend" + slot).val(item.comp);
                    $("#HiddenAgility" + slot).val(item.comp);
                    $("#HiddenLuck" + slot).val(item.comp);
                    slotMaxCounts[slot] = item.count > 1 ? Math.max(999, item.count) : 1;

                    if (!instant) {
                        var keys = item.valid + "." + item.str + "." + item.comp + "." + item.comp + "." + item.comp + "." + item.comp;
                        var box = $("#td_item" + slot);
                        box.html('<img src="../Images/uber-loading.gif"/>');
                        jQuery.ajax({
                            type: "POST",
                            url: "mainRequest.ashx/AddItemsMail",
                            data: "{GoodIDs:" + item.id + ",Keys:'" + keys + "',isPopup:1}",
                            contentType: "application/json; charset=utf-8",
                            dataType: "json",
                            success: function (message) {
                                box.html(message.d);
                                renderSlotCountBadge(slot);
                            }
                        });
                    }
                })(i + 1, pack.items[i]);
            }
            updateSlotSummary();

            if (instant) {
                call_SendMail();
            }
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

        var CATALOG_FILTERS = {
            "-1": [
                { key: "all", label: "★ Tất cả Top-Notch" },
                { key: "weapons", label: "⚔ Vũ khí" },
                { key: "armor", label: "👑 Nón / Áo / Set" },
                { key: "jewelry", label: "💍 Trang sức & Cánh" },
                { key: "offhand", label: "🛡 Vũ khí phụ" },
                { key: "beads", label: "🔮 S-Châu báu Lv5" },
                { key: "upgrade", label: "💎 Đá & Mũi khoan" },
                { key: "pets", label: "🐉 Pet & Đồ Pet" }
            ],
            "11": [
                { key: "all", label: "Tất cả đạo cụ" },
                { key: "event", label: "🎉 Đạo cụ Event", cls: "pill-event" },
                { key: "no_event", label: "🚫 Ẩn đạo cụ Event" },
                { key: "core", label: "⚡ Cường hóa & Hỗ trợ" },
                { key: "beads", label: "🔮 Châu báu" },
                { key: "fragment", label: "🧩 Mảnh ghép" },
                { key: "box", label: "🎁 Túi quà / Rương" }
            ]
        };

        var catalogState = { categoryId: -1, filter: "all", keyword: "" };
        var catalogSearchTimer = null;

        function renderCatalogFilterPills() {
            var $pills = $("#catalogFilterPills");
            var list = CATALOG_FILTERS[String(catalogState.categoryId)];
            if (!list || !list.length) {
                $pills.empty().hide();
                return;
            }
            var html = "";
            for (var i = 0; i < list.length; i++) {
                var f = list[i];
                var cls = "filter-pill" + (f.cls ? " " + f.cls : "") + (catalogState.filter === f.key ? " active" : "");
                html += '<button type="button" class="' + cls + '" onclick="selectCatalogFilter(\'' + f.key + '\')">' + f.label + '</button>';
            }
            $pills.html(html).show();
        }

        window.onCatalogCategorySelected = function (categoryId, pageNumber, showPaginator) {
            if (catalogState.categoryId !== categoryId) {
                catalogState.categoryId = categoryId;
                catalogState.filter = "all";
                catalogState.keyword = "";
                $("#txtCatalogFilter").val("");
            }
            renderCatalogFilterPills();
            loading_ItemIcon_Filtered(catalogState.categoryId, pageNumber || 1, showPaginator !== false, catalogState.filter, catalogState.keyword);
        };

        function selectCatalogFilter(filterKey) {
            catalogState.filter = filterKey || "all";
            renderCatalogFilterPills();
            loading_ItemIcon_Filtered(catalogState.categoryId, 1, true, catalogState.filter, catalogState.keyword);
        }

        function applyCatalogSearch() {
            catalogState.keyword = $.trim($("#txtCatalogFilter").val());
            loading_ItemIcon_Filtered(catalogState.categoryId, 1, true, catalogState.filter, catalogState.keyword);
        }

        function clearCatalogSearch() {
            $("#txtCatalogFilter").val("");
            if (catalogState.keyword !== "") {
                catalogState.keyword = "";
                loading_ItemIcon_Filtered(catalogState.categoryId, 1, true, catalogState.filter, "");
            }
        }

        $(function () {
            var name = null;
            try { name = localStorage.getItem("GameAdmin.receiver"); } catch (e) { }
            if (name) {
                $("#TxtUserName").val(name);
                $("#TxtUserMoney").val(name);
            }
            // Highlight selected category in sidebar
            $(document).on("click", "#NavigationMenu2 a", function () {
                $("#NavigationMenu2 a").removeClass("cat-active");
                $(this).addClass("cat-active");
            });
            $("#NavigationMenu2 a").first().addClass("cat-active");
            $("#inputTemplateID").keypress(function (e) {
                if (e.keyCode == 13) { validate(); return false; }
            });
            $("#txtCatalogFilter").on("keydown", function (e) {
                if (e.keyCode === 13) {
                    e.preventDefault();
                    if (catalogSearchTimer) clearTimeout(catalogSearchTimer);
                    applyCatalogSearch();
                    return false;
                }
            }).on("keyup", function (e) {
                if (e.keyCode === 13) return;
                if (catalogSearchTimer) clearTimeout(catalogSearchTimer);
                catalogSearchTimer = setTimeout(applyCatalogSearch, 260);
            });
            $("#list_Items").on("scroll", function () {
                if (window.hideItemPopup) window.hideItemPopup();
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
            <!-- Quick Actions Bar: Top-Notch Item Packs -->
            <div class="qa-card" style="margin-bottom:16px;">
                <div class="qa-head">
                    <span class="qa-title">&#9889; Quick Actions — Gói Vật Phẩm Top-Notch</span>
                    <label class="qa-mode" title="Bật để bấm là gửi thẳng vào hộp thư tài khoản nhận; tắt để nạp vào 5 ô xem &amp; tùy chỉnh trước">
                        <input type="checkbox" id="chkInstantSend" />
                        Gửi ngay lập tức (1-click)
                    </label>
                </div>
                <div class="qa-grid">
                    <button type="button" class="qa-btn" onclick="applyTopPack('weapons')">
                        <span class="qa-btn-name">&#9876; Top Vũ Khí Legend +12</span>
                        <span class="qa-btn-desc">Băng Vương Côn, Theia, Thương Cổ, Rìu Thần, Hoa Tuyết</span>
                    </button>
                    <button type="button" class="qa-btn" onclick="applyTopPack('jewelry')">
                        <span class="qa-btn-name">&#128141; Trang Sức 13 Tuổi +10</span>
                        <span class="qa-btn-desc">2 Vòng Tay +10, 2 Nhẫn +10, Dây Chuyền 13 Tuổi</span>
                    </button>
                    <button type="button" class="qa-btn" onclick="applyTopPack('offhand')">
                        <span class="qa-btn-name">&#128737; Vũ Khí Phụ, Cánh &amp; Set</span>
                        <span class="qa-btn-desc">Thiên Sứ +12, Khiên +12, Cánh Cát Bụi, Huy Chương, Thánh Gióng</span>
                    </button>
                    <button type="button" class="qa-btn" onclick="applyTopPack('armor')">
                        <span class="qa-btn-name">&#128081; Áo &amp; Nón Top +12 (Nam/Nữ)</span>
                        <span class="qa-btn-desc">Vua Thủ Vệ + Hoàng Kim Thần Long Giáp (+12 Full 50)</span>
                    </button>
                    <button type="button" class="qa-btn" onclick="applyTopPack('drillsAll')">
                        <span class="qa-btn-name">&#128295; Full Mũi Khoan Cấp 1–5</span>
                        <span class="qa-btn-desc">Mũi khoan cấp 1, 2, 3, 4, 5 (mỗi loại x999)</span>
                    </button>
                    <button type="button" class="qa-btn" onclick="applyTopPack('enhance')">
                        <span class="qa-btn-name">&#128142; Đá Cường Hóa &amp; Tăng Bậc</span>
                        <span class="qa-btn-desc">Đá CH5, Bùa 100%, Đá tăng bậc, Chúc phúc Công/Thủ (x999)</span>
                    </button>
                    <button type="button" class="qa-btn" onclick="applyTopPack('drills')">
                        <span class="qa-btn-name">&#128293; Chúc Phúc TT &amp; Chiến Hồn</span>
                        <span class="qa-btn-desc">Chúc phúc TT, Nguồn SM, Chiến hồn đơn, Đá tím, Đá MH (x999)</span>
                    </button>
                    <button type="button" class="qa-btn" onclick="applyTopPack('pets')">
                        <span class="qa-btn-name">&#128009; Pet 5 Sao &amp; Manh Hóa</span>
                        <span class="qa-btn-desc">Rồng Băng Giá, Phượng Hoàng Lửa, Huyền Vũ, Đá MH, Thức ăn</span>
                    </button>
                    <button type="button" class="qa-btn" onclick="applyTopPack('cardsAll')">
                        <span class="qa-btn-name">&#127183; Full Bộ Thẻ Bài (49 thẻ)</span>
                        <span class="qa-btn-desc">Toàn bộ thẻ bài trong game, mỗi loại x1 (dùng 49/50 ô)</span>
                    </button>
                    <button type="button" class="qa-btn" onclick="applyTopPack('trainWater3')">
                        <span class="qa-btn-name">&#128167; Nước Tu Luyện Cấp 3 x99,999</span>
                        <span class="qa-btn-desc">99,999 nước tu luyện cấp 3 (tự chia thư theo giới hạn stack)</span>
                    </button>
                    <button type="button" class="qa-btn" onclick="applyTopPack('beadsDmg5')">
                        <span class="qa-btn-name">&#128165; 5x S-Sát Thương Lv5</span>
                        <span class="qa-btn-desc">5 viên SChâu báu thuộc tính - Sát thương Lv5 (1 lần gửi)</span>
                    </button>
                    <button type="button" class="qa-btn" onclick="applyTopPack('beadsGuard5')">
                        <span class="qa-btn-name">&#128737; 5x S-Hộ Giáp Lv5</span>
                        <span class="qa-btn-desc">5 viên SChâu báu thuộc tính - Hộ giáp Lv5 (1 lần gửi)</span>
                    </button>
                    <button type="button" class="qa-btn" onclick="applyTopPack('beadsAtk')">
                        <span class="qa-btn-name">&#10024; S-Châu Báu Công Lv5</span>
                        <span class="qa-btn-desc">Xuyên giáp, Bạo kích, Hút máu, Thần báo, Sát thương Lv5</span>
                    </button>
                    <button type="button" class="qa-btn" onclick="applyTopPack('beadsDef')">
                        <span class="qa-btn-name">&#128304; S-Châu Báu Thủ Lv5</span>
                        <span class="qa-btn-desc">Chống đào, Hấp thụ, Nộ, Hộ giáp Lv5 + 999 Đá tím</span>
                    </button>
                </div>
            </div>

            <div class="mail-grid">
                <!-- Left Column: Mail Form + 5 Attachment Slots -->
                <div class="panel-card">
                    <div class="card-head">
                        <span class="card-title">&#9993; Thông tin thư gửi</span>
                        <span id="slotSummaryBadge" class="card-badge">Tối đa 50 ô · tự tách 5/thư</span>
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

                    <div id="dynamicSlotInputs" style="display:none;"></div>
                    <div id="slotsGrid" class="slots-grid">
                        <div class="slot-card" data-slot="1">
                            <div id="td_item1" class="slot-preview"><span class="slot-empty">Trống #1</span></div>
                            <div class="slot-actions">
                                <button type="button" class="slot-btn opt" onclick="custom_Items(1, 'customItems');">Tùy chọn</button>
                                <button type="button" class="slot-btn del" onclick="del_ItemsAtt(1);">Xóa</button>
                            </div>
                        </div>
                        <div class="slot-card" data-slot="2">
                            <div id="td_item2" class="slot-preview"><span class="slot-empty">Trống #2</span></div>
                            <div class="slot-actions">
                                <button type="button" class="slot-btn opt" onclick="custom_Items(2, 'customItems');">Tùy chọn</button>
                                <button type="button" class="slot-btn del" onclick="del_ItemsAtt(2);">Xóa</button>
                            </div>
                        </div>
                        <div class="slot-card" data-slot="3">
                            <div id="td_item3" class="slot-preview"><span class="slot-empty">Trống #3</span></div>
                            <div class="slot-actions">
                                <button type="button" class="slot-btn opt" onclick="custom_Items(3, 'customItems');">Tùy chọn</button>
                                <button type="button" class="slot-btn del" onclick="del_ItemsAtt(3);">Xóa</button>
                            </div>
                        </div>
                        <div class="slot-card" data-slot="4">
                            <div id="td_item4" class="slot-preview"><span class="slot-empty">Trống #4</span></div>
                            <div class="slot-actions">
                                <button type="button" class="slot-btn opt" onclick="custom_Items(4, 'customItems');">Tùy chọn</button>
                                <button type="button" class="slot-btn del" onclick="del_ItemsAtt(4);">Xóa</button>
                            </div>
                        </div>
                        <div class="slot-card" data-slot="5">
                            <div id="td_item5" class="slot-preview"><span class="slot-empty">Trống #5</span></div>
                            <div class="slot-actions">
                                <button type="button" class="slot-btn opt" onclick="custom_Items(5, 'customItems');">Tùy chọn</button>
                                <button type="button" class="slot-btn del" onclick="del_ItemsAtt(5);">Xóa</button>
                            </div>
                        </div>
                    </div>
                    <div class="slot-send-bar">
                        <input onclick="call_SendMail();" id="Button1" type="button" value="Gửi Mail" class="btn-send-mail" />
                        <button type="button" class="btn-clear-form" onclick="clearForm();">Làm mới ô</button>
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
                            <div class="catalog-toolbar">
                                <div class="catalog-search-row">
                                    <input id="txtCatalogFilter" type="text" placeholder="Lọc nhanh theo tên hoặc ID trong mục hiện tại..." />
                                    <button type="button" class="btn-filter-clear" onclick="clearCatalogSearch();" title="Xóa từ khóa lọc">Xóa</button>
                                </div>
                                <div id="catalogFilterPills" class="filter-pills" style="display:none;"></div>
                            </div>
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
        loading_ItemIcon(-1, 1, true);
    </script>
</asp:Content>
