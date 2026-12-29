using UnityEngine;

namespace Trellis
{
	internal static partial class MenuHost
	{
		private struct Kept
		{
			private float m_asked;
			private float m_shown;

			internal void fit(ref float value, float min, float max, bool held)
			{
				float fitted = FastMath.clamp(value, min, max);
				if (value != m_shown)
					m_asked = held ? fitted : value;

				m_shown = FastMath.clamp(m_asked, min, max);
				value = m_shown;
			}

			internal void snap(float before, float value)
			{
				if (before != m_shown || m_asked == m_shown)
					m_asked = value;

				m_shown = value;
			}
		}

		private const float kMinDpi = 0.0001f;

		private static Kept m_keptX;
		private static Kept m_keptY;
		private static Kept m_keptW;
		private static Kept m_keptH;

		private static float minW => FastMath.min(MenuHost.kMinW, MenuHost.designW);
		private static float minH => FastMath.min(MenuHost.kMinH, MenuHost.designH);

		internal static Rect clampPopup(Rect rect)
		{
			float designHeight = MenuHost.designH;
			if (RectMath.yMax(rect) > designHeight)
				rect.m_YMin = designHeight - RectMath.h(rect);

			if (RectMath.y(rect) < 0f)
				rect.m_YMin = 0f;

			float designWidth = MenuHost.designW;
			if (RectMath.xMax(rect) > designWidth)
				rect.m_XMin = designWidth - RectMath.w(rect);

			if (RectMath.x(rect) < 0f)
				rect.m_XMin = 0f;
			return rect;
		}

		internal static void clampWindow()
		{
			float designW = MenuHost.designW;

			float designH = MenuHost.designH;

			MenuHost.holdTop();
			MenuHost.clampSize(designW, designH);

			bool wide = MenuHost.winW >= designW;

			float minX = wide ? 0f : MenuHost.kMinTitle + MenuHost.kEdgeSize - MenuHost.winW;

			float maxX = wide ? 0f : designW - MenuHost.kMinTitle - MenuHost.kEdgeSize;

			float maxY = MenuHost.winH >= designH ? 0f : designH - MenuHost.kTitleH;

			bool held = MenuHost.m_drag.active;
			MenuHost.m_keptX.fit(ref MenuHost.m_winX, minX, maxX, held);

			MenuHost.m_keptY.fit(ref MenuHost.m_winY, 0f, maxY, held);
		}

		internal static Vector2 overlayRoom => VectorMath.v2(MenuHost.kBaseWidth, MenuHost.baseHeight);
		internal static Vector2 scaledRoom => VectorMath.v2(MenuHost.designW, MenuHost.designH);

		internal static void clampOverlay(ref float winX, ref float winY, ref float winW, ref float winH, float minW, float minH) => LayoutMath.clampWindow(ref winX, ref winY, ref winW, ref winH, minW, minH, MenuHost.kBaseWidth, MenuHost.baseHeight);
		internal static void clampScaled(ref float winX, ref float winY, ref float winW, ref float winH, float minW, float minH) => LayoutMath.clampWindow(ref winX, ref winY, ref winW, ref winH, minW, minH, MenuHost.designW, MenuHost.designH);

		private static void setDpi(float scale)
		{
			float previous = Gui.DpiScale;
			if (FastMath.approximately(previous, scale))
				return;

			Gui.DpiScale = scale;

			if (Gui.screenHeight <= 0f)
				return;

			MenuHost.recenter(previous / scale);
		}

		private static void recenter(float ratio)
		{
			float centerX = (MenuHost.m_winX + MenuHost.winW * 0.5f) * ratio;
			float centerY = (MenuHost.m_winY + MenuHost.winH * 0.5f) * ratio;

			float designW = MenuHost.designW;
			float designH = MenuHost.designH;
			MenuHost.clampSize(designW, designH);

			MenuHost.m_winX = FastMath.clamp(centerX - MenuHost.winW * 0.5f, 0f, FastMath.max(0f, designW - MenuHost.winW));
			MenuHost.m_winY = FastMath.clamp(centerY - MenuHost.winH * 0.5f, 0f, FastMath.max(0f, designH - MenuHost.winH));
		}

		private static void clampSize(float designW, float designH)
		{
			bool held = MenuHost.m_drag.active;
			MenuHost.m_keptW.fit(ref MenuHost.winW, MenuHost.minW, designW, held);

			MenuHost.m_keptH.fit(ref MenuHost.winH, MenuHost.minH, designH, held);
		}

		// bottom stay while top held past screen
		private static void holdTop()
		{
			bool past = (MenuHost.m_drag.m_resizeEdges & WindowChrome.kEdgeTop) != 0 && MenuHost.m_winY < 0f;
			if (!past)
				return;

			MenuHost.winH += MenuHost.m_winY;
			MenuHost.m_winY = 0f;
		}

		private static void snapWindow()
		{
			Rect before = MenuHost.windowRect;

			LayoutMath.snapWindow(ref MenuHost.m_winX, ref MenuHost.m_winY, ref MenuHost.winW, ref MenuHost.winH, MenuHost.minW, MenuHost.minH);

			MenuHost.m_keptX.snap(RectMath.x(before), MenuHost.m_winX);

			MenuHost.m_keptY.snap(RectMath.y(before), MenuHost.m_winY);

			MenuHost.m_keptW.snap(RectMath.w(before), MenuHost.winW);

			MenuHost.m_keptH.snap(RectMath.h(before), MenuHost.winH);
		}

		private static int detectEdges(Vector2 mouse) => WindowChrome.detectEdges(RectMath.create(MenuHost.m_winX, MenuHost.m_winY, MenuHost.winW, MenuHost.winH), mouse);
		private static void drawEdges(int edges) => WindowChrome.animateEdges(RectMath.create(MenuHost.m_winX, MenuHost.m_winY, MenuHost.winW, MenuHost.winH), edges, WindowChrome.kMenuWindow);
	}
}
