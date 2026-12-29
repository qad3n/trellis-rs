using UnityEngine;

namespace Trellis
{
	internal static partial class MenuHost
	{
		private const float kMinDpi = 0.0001f;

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

		internal static Vector2 overlayRoom => VectorMath.v2(MenuHost.kBaseWidth, MenuHost.baseHeight);
		internal static Vector2 scaledRoom => VectorMath.v2(MenuHost.designW, MenuHost.designH);

		internal static void clampOverlay(ref float winX, ref float winY, ref float winW, ref float winH, float minW, float minH) => LayoutMath.clampWindow(ref winX, ref winY, ref winW, ref winH, minW, minH, MenuHost.kBaseWidth, MenuHost.baseHeight);
		internal static void clampScaled(ref float winX, ref float winY, ref float winW, ref float winH, float minW, float minH) => LayoutMath.clampWindow(ref winX, ref winY, ref winW, ref winH, minW, minH, MenuHost.designW, MenuHost.designH);
	}
}
