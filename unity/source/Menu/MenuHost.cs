using System;
using System.Collections.Generic;
using UnityEngine;

namespace Trellis
{
	internal static partial class MenuHost
	{
		private static class Defaults
		{
			internal const int kH = 750;
			internal const int kW = 850;
			internal const int kX = 50;
			internal const int kY = 50;
		}

		internal const float kPad = 10f;
		internal const float kScrollThickness = 8f;
		internal const float kContentMargin = Layout.kBlockGap;
		private const float kScrollReserve = MenuHost.kScrollThickness + MenuHost.kContentMargin;
		private const float kFadeHeight = 32f;
		internal const float kScrollSpeed = 40f;
		internal const float kBaseWidth = Gui.kDesignWidth;
		internal const float kSwatchW = 22f;
		internal const float kLabelW = 125f;
		internal const float kDropdownW = 120f;
		internal const float kItemH = 24f;
		internal const float kFieldH = 24f;
		private const float kNotifySeconds = 5f;
		private const int kNoTab = -1;
		// body text size of the window over the page one
		private const float kPageZoom = 10f / 15f;

		private static readonly List<PopupRow> kPopups = new List<PopupRow>();

		private static TabRow[] m_tabs = Array.Empty<TabRow>();
		private static ScrollState[] m_tabScroll = Array.Empty<ScrollState>();
		private static float[] m_contentHeights = Array.Empty<float>();
		private static Action m_onFailure;
		private static Func<KeyCode, bool> m_toggleKey;

		[Config]
		internal static float winW = MenuHost.Defaults.kW;

		[Config]
		internal static float winH = MenuHost.Defaults.kH;

		internal static bool m_visible;
		private static MotionValue m_windowLight;
		private static float m_winX = MenuHost.Defaults.kX;
		private static float m_winY = MenuHost.Defaults.kY;
		private static Rect m_page;
		private static bool m_resizing;
		private static float m_cachedScale;
		private static float m_zoom = 1f;
		private static float m_scaleWidth = -1f;
		private static float m_scaleDpi = -1f;
		private static Matrix4x4 m_matrix = VectorMath.kIdentityMatrix;
		private static int m_activeTab = MenuHost.kNoTab;
		private static float m_failureNotify = -MenuHost.kNotifySeconds;

		internal static float dpiScale { get => Gui.DpiScale; set => Gui.DpiScale = value; }

		internal static bool windowShown => MenuHost.m_visible || !Fade.dark(MenuHost.m_windowLight);
		internal static bool hosting => MenuHost.m_activeTab != MenuHost.kNoTab;
		internal static float designW => MenuHost.kBaseWidth / FastMath.max(MenuHost.dpiScale * MenuHost.m_zoom, MenuHost.kMinDpi);
		internal static float designH => Gui.screenHeight / Gui.designScale(MenuHost.m_zoom);
		internal static float baseHeight => Gui.screenHeight / Gui.baseScale();

		internal static Vector2 mousePosition { get; set; }
		internal static Vector2 scrollMouse { get; set; }

		internal static bool popupShown => MenuHost.m_popupActive || Widgets.dropdownOpen || Widgets.m_multiId != null || ColorPicker.popupOpen || MenuHost.popupOpen();
		private static float displayFade => Fade.frame(ref MenuHost.m_windowLight, MenuHost.m_visible, MotionMath.extent(MenuHost.winW, MenuHost.winH), AnimationConfig.windowEnabled);
		private static bool layeredPopup => MenuHost.m_popupActive || Widgets.menuLayered || Widgets.m_multiId != null || ColorPicker.popupOpen;
		internal static Rect windowRect => RectMath.create(MenuHost.m_winX, MenuHost.m_winY, MenuHost.winW, MenuHost.winH);

		internal static void setTabs(TabRow[] tabs)
		{
			MenuHost.m_tabs = tabs;
			MenuHost.m_tabScroll = new ScrollState[tabs.Length];
			MenuHost.m_contentHeights = new float[tabs.Length];
			MenuHost.m_activeTab = MenuHost.kNoTab;
		}

		internal static void addPopup(PopupRow popup) => MenuHost.kPopups.Add(popup);

		internal static void setFailure(Action notify) => MenuHost.m_onFailure = notify;

		internal static void setToggle(Func<KeyCode, bool> togglesMenu) => MenuHost.m_toggleKey = togglesMenu;

		internal static bool toggles(KeyCode key) => MenuHost.m_toggleKey != null && MenuHost.m_toggleKey(key);

		internal static bool toggle()
		{
			InputFocus.clear();

			MenuHost.m_visible = !MenuHost.m_visible;
			if (MenuHost.m_visible)
			{
				MenuHost.snapPopups();
				MenuHost.armCursor();
			}
			else
				MenuHost.saveCursor();

			return MenuHost.m_visible;
		}

		// window drawn by another renderer
		internal static bool update(Rect window, bool captureInput)
		{
			MenuHost.m_winX = RectMath.x(window);
			MenuHost.m_winY = RectMath.y(window);
			MenuHost.winW = RectMath.w(window);
			MenuHost.winH = RectMath.h(window);

			if (!MenuHost.windowShown)
			{
				if (MenuHost.popupShown)
					MenuHost.snapPopups();

				MenuHost.restoreInput();
				return false;
			}

			// game relock during close fade
			if (MenuHost.m_visible)
			{
				Cursor.visible = true;
				Cursor.lockState = CursorLockMode.None;

				MenuHost.restoreCursor();
			}

			bool capturing = MenuHost.m_visible && captureInput;
			if (capturing)
				MenuHost.blockInput();
			else
				MenuHost.restoreInput();
			return capturing;
		}

		// page of that window this host fills
		internal static void showPage(int tab, Rect page)
		{
			MenuHost.m_resizing = MenuHost.m_activeTab == tab && (RectMath.w(page) != RectMath.w(MenuHost.m_page) || RectMath.h(page) != RectMath.h(MenuHost.m_page));
			MenuHost.m_page = page;
			if (MenuHost.m_activeTab == tab)
				return;

			MenuHost.snapPopups();

			MenuHost.m_activeTab = tab;
		}

		internal static void hidePage() => MenuHost.showPage(MenuHost.kNoTab, MenuHost.m_page);

		internal static void onGUI()
		{
			if (!MenuHost.windowShown)
			{
				MenuHost.restoreInput();
				return;
			}

			EventType eventType = Event.current.type;
			if (eventType == EventType.MouseMove)
				return;

			Theme.init();

			MenuAnimation.beginFrame();

			float screenW = Gui.screenWidth;
			if (screenW != MenuHost.m_scaleWidth || MenuHost.dpiScale != MenuHost.m_scaleDpi)
			{
				MenuHost.m_cachedScale = screenW / MenuHost.kBaseWidth * MenuHost.dpiScale * MenuHost.kPageZoom;
				MenuHost.m_matrix = MatrixMath.scale(VectorMath.v3(MenuHost.m_cachedScale, MenuHost.m_cachedScale, 1f));
				MenuHost.m_scaleWidth = screenW;
				MenuHost.m_scaleDpi = MenuHost.dpiScale;
			}

			float scale = MenuHost.m_cachedScale;
			MenuHost.mousePosition = MenuHost.designMouse(scale);

			Matrix4x4 prevMatrix = Gui.matrix;

			Gui.matrix = MenuHost.m_matrix;
			MenuHost.m_zoom = MenuHost.kPageZoom;

			float fade = MenuHost.displayFade;

			Color prevColor = Gui.color;

			GuiState saved = Gui.capture();

			Gui.color = ColorMath.withAlpha(ColorMath.kWhite, fade * Theme.menuAlpha);

			try
			{
				MenuHost.draw();
			}
			catch (Exception ex)
			{
				Gui.unwind(saved);

				MenuHost.noteFailure(ex);
			}
			finally
			{
				Gui.color = prevColor;
				Gui.matrix = prevMatrix;
				MenuHost.m_zoom = 1f;

				InputFocus.endFrame();

				MenuAnimation.endFrame();
			}
		}

		internal static void closePopups()
		{
			MenuHost.closeFloats();
			foreach (PopupRow popup in MenuHost.kPopups)
				popup.m_close?.Invoke();
		}

		internal static void closeFloats()
		{
			InputFocus.clear();

			Widgets.snapDropdown();
			Widgets.snapMulti();
			Widgets.closeKeybind();
			Widgets.closeEdit();

			ColorPicker.snapClose();
		}

		internal static void cleanup()
		{
			MenuHost.m_visible = false;
			MenuHost.m_windowLight = MotionValue.at(0f);

			InputFocus.clear();

			MenuHost.snapPopups();

			MenuAnimation.reset();

			Backdrop.cleanup();

			MenuHost.restoreInput();
		}

		private static Rect zoomed(Rect rect) => RectMath.create(RectMath.x(rect) / MenuHost.kPageZoom, RectMath.y(rect) / MenuHost.kPageZoom, RectMath.w(rect) / MenuHost.kPageZoom, RectMath.h(rect) / MenuHost.kPageZoom);

		private static void noteFailure(Exception ex)
		{
			UiLog.exception("MenuHost.draw", ex);

			InputFocus.clear();

			MenuHost.snapPopups();

			float now = Gui.unscaledTime;
			if (now - MenuHost.m_failureNotify < MenuHost.kNotifySeconds)
				return;

			MenuHost.m_failureNotify = now;

			MenuHost.m_onFailure?.Invoke();
		}

		private static void snapPopups()
		{
			MenuHost.closePopups();
			MenuHost.snapPopup();
		}

		private static bool popupOpen()
		{
			foreach (PopupRow popup in MenuHost.kPopups)
			{
				if (popup.m_open != null && popup.m_open())
					return true;
			}
			return false;
		}

		private static void draw()
		{
			MenuHost.m_frameTooltip = default;

			if (!MenuHost.hosting)
				return;

			StyleSpec skin = Theme.skin;
			Rect viewRect = MenuHost.zoomed(MenuHost.m_page);

			int tabIndex = MenuHost.m_activeTab;
			ColorPicker.readPopup(viewRect, MenuHost.m_tabScroll[tabIndex].m_position);

			Widgets.readDropdown(viewRect, MenuHost.m_tabScroll[tabIndex].m_position);
			Widgets.readMulti(viewRect, MenuHost.m_tabScroll[tabIndex].m_position);

			foreach (PopupRow popup in MenuHost.kPopups)
				popup.m_dismiss?.Invoke(viewRect, MenuHost.m_tabScroll[tabIndex].m_position);

			MenuHost.pollPopup();

			bool layered = MenuHost.layeredPopup;

			bool popupOpen = layered || MenuHost.popupOpen();

			if (layered)
				MenuHost.consumeDown0();

			float dimAlpha = FastMath.clamp01(MenuHost.popupDim() * AnimationConfig.DimStrength);

			Color undimmed = Gui.color;

			float dimFactor = FastMath.lerp(1f, skin.m_dim, dimAlpha);
			Gui.color = ColorMath.shade(undimmed, dimFactor);

			float itemW = MenuHost.itemWidth(tabIndex, RectMath.w(viewRect), RectMath.h(viewRect));

			float virtualH = MenuHost.virtualHeight(tabIndex, RectMath.h(viewRect));

			Rect virtualRect = RectMath.create(0, 0, itemW, virtualH);

			float maxScroll = LayoutMath.scrollMax(virtualH, RectMath.h(viewRect));

			// unity scroll view eat unused wheel events
			bool wheel = Event.current.type == EventType.ScrollWheel && (popupOpen || RectMath.contains(viewRect, MenuHost.mousePosition));
			if (wheel)
				Event.current.Use();

			Widgets.easeScroll(ref MenuHost.m_tabScroll[tabIndex], maxScroll);

			Vector2 scrollPosition = MenuHost.m_tabScroll[tabIndex].m_position;

			bool mouseIn = RectMath.contains(viewRect, MenuHost.mousePosition);
			MenuHost.scrollMouse = (popupOpen || !mouseIn) ? MenuHost.kOffscreenMouse : VectorMath.v2(MenuHost.mousePosition.x - RectMath.x(viewRect) + scrollPosition.x, MenuHost.mousePosition.y - RectMath.y(viewRect) + scrollPosition.y);

			bool pressed = !popupOpen && maxScroll > 0f && MenuHost.rawDown0;
			if (pressed)
			{
				Rect scrollHit = RectMath.create(RectMath.xMax(viewRect) - MenuHost.scrollReserve(true), RectMath.y(viewRect), MenuHost.scrollReserve(true), RectMath.h(viewRect));
				if (RectMath.contains(scrollHit, MenuHost.mousePosition))
					MenuHost.consumeDown0();
			}

			Vector2 scrollResult = Gui.beginScroll(viewRect, scrollPosition, virtualRect);

			bool freezeContent = popupOpen && !Gui.repainting;
			if (freezeContent)
				Gui.enabled = false;

			MenuAnimation.setContent(VectorMath.v2(RectMath.x(viewRect) - scrollPosition.x, RectMath.y(viewRect) - scrollPosition.y), RectMath.w(viewRect));
			using (MenuHost.beginViewport(scrollPosition.y, scrollPosition.y + RectMath.h(viewRect), !popupOpen))
				MenuHost.m_contentHeights[tabIndex] = MenuHost.m_tabs[tabIndex].m_draw(itemW, RectMath.h(viewRect));

			if (freezeContent)
				Gui.enabled = true;

			Gui.endScroll();

			Widgets.syncDrag(ref MenuHost.m_tabScroll[tabIndex], scrollResult.y);

			if (!popupOpen)
				Widgets.applyWheel(viewRect, ref MenuHost.m_tabScroll[tabIndex], maxScroll, MenuHost.kScrollSpeed, MenuHost.mousePosition);

			float scrollW = skin.m_sizes.m_scrollbar;
			float scrollX = RectMath.xMax(viewRect) - scrollW;
			if (Widgets.scrollbarVisible(ref MenuHost.m_tabScroll[tabIndex], maxScroll))
				Widgets.scrollbarAt(scrollX, RectMath.y(viewRect), scrollW, RectMath.h(viewRect), maxScroll, ref MenuHost.m_tabScroll[tabIndex], MenuHost.mousePosition, MenuHost.rawDown0 && !popupOpen);

			scrollPosition = MenuHost.m_tabScroll[tabIndex].m_position;
			MenuHost.drawFades(viewRect, itemW, scrollPosition.y, maxScroll);

			Gui.color = undimmed;

			Widgets.dropdownPopup(viewRect, scrollPosition);
			Widgets.multiPopup(viewRect, scrollPosition);

			MenuHost.drawPopups(viewRect, scrollPosition, false);

			ColorPicker.drawPopup(viewRect, scrollPosition);

			MenuHost.drawPopups(viewRect, scrollPosition, true);

			MenuHost.drawTooltip();
			MenuHost.drawPopup();
		}

		private static void drawPopups(Rect viewRect, Vector2 scrollPosition, bool abovePicker)
		{
			foreach (PopupRow popup in MenuHost.kPopups)
			{
				if (popup.m_abovePicker == abovePicker)
					popup.m_draw?.Invoke(viewRect, scrollPosition);
			}
		}

		private static float popupDim()
		{
			float alpha = 0f;
			if (Widgets.m_dropdownAnim != null)
				alpha = FastMath.max(alpha, MenuAnimation.alphaOf(Widgets.m_dropdownAnim));

			if (Widgets.m_multiAnim != null)
				alpha = FastMath.max(alpha, MenuAnimation.alphaOf(Widgets.m_multiAnim));

			string pickerId = ColorPicker.activeAnim;
			if (pickerId != null)
				alpha = FastMath.max(alpha, MenuAnimation.alphaOf(pickerId));

			foreach (PopupRow popup in MenuHost.kPopups)
			{
				if (popup.m_alpha != null)
					alpha = FastMath.max(alpha, popup.m_alpha());
			}
			return alpha;
		}

		private static bool ownsScroll(int tab)
		{
			Func<bool> owns = MenuHost.m_tabs[tab].m_ownsScroll;
			return owns != null && owns();
		}

		private static float itemWidth(int tab, float contentW, float viewH)
		{
			if (MenuHost.ownsScroll(tab))
				return contentW;

			return contentW - MenuHost.scrollReserve(MenuHost.m_contentHeights[tab] > viewH);
		}

		private static float scrollReserve(bool scrolls)
		{
			if (Theme.skin.m_reserve > 0f)
				return Theme.skin.m_reserve;

			return scrolls ? MenuHost.kScrollReserve : 0f;
		}

		private static float virtualHeight(int tab, float viewH)
		{
			if (MenuHost.ownsScroll(tab))
				return viewH;

			return FastMath.max(MenuHost.m_contentHeights[tab], viewH);
		}

		private static void drawFades(Rect viewRect, float contentW, float scrollY, float maxScroll)
		{
			if (maxScroll <= 0f)
				return;

			Color prevColor = Gui.color;

			float fade = MenuHost.displayFade;

			float bandShare = fade * fade;

			float topStrength = FastMath.clamp01(scrollY / MenuHost.kFadeHeight) * bandShare;
			if (topStrength > 0f)
			{
				Gui.color = ColorMath.fade(prevColor, GraphicsInfo.fadeAlpha(topStrength));

				ScrollFade.draw(MenuHost.windowRect, MenuHost.fadeBand(viewRect, contentW, RectMath.y(viewRect)), true, MenuHost.kContentMargin);
			}

			float bottomStrength = FastMath.clamp01((maxScroll - scrollY) / MenuHost.kFadeHeight) * bandShare;
			if (bottomStrength > 0f)
			{
				Gui.color = ColorMath.fade(prevColor, GraphicsInfo.fadeAlpha(bottomStrength));

				ScrollFade.draw(MenuHost.windowRect, MenuHost.fadeBand(viewRect, contentW, RectMath.yMax(viewRect) - MenuHost.kFadeHeight), false, MenuHost.kContentMargin);
			}
			Gui.color = prevColor;
		}

		private static Rect fadeBand(Rect viewRect, float contentW, float y) => RectMath.create(RectMath.x(viewRect) - MenuHost.kContentMargin, y, contentW + MenuHost.kContentMargin * 2f, MenuHost.kFadeHeight);
	}
}
