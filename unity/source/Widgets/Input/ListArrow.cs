using System;
using UnityEngine;

namespace Trellis
{
	internal static partial class Widgets
	{
		private static class ArrowShape
		{
			internal const float kWidth = 8f;
			internal const float kHeight = 4f;
			internal const float kReach = ArrowShape.kWidth * 0.5f;
			internal const float kStroke = 2f;
			internal const float kWedgeRight = 10f;
			internal const float kChevronRight = 10f;
			internal const float kShadeLift = 1f;
			// room around shape for soft edges
			internal const int kMargin = 2;
			internal const int kTexels = 4;
			internal const int kTexelsW = ((int)ArrowShape.kWidth + ArrowShape.kMargin * 2) * ArrowShape.kTexels;
			internal const int kTexelsH = ((int)ArrowShape.kHeight + ArrowShape.kMargin * 2) * ArrowShape.kTexels;
		}

		private static readonly Color kArrowInk = ColorHex.parse("989898");
		private static readonly Color kArrowShade = ColorHex.parse("000000");

		private static Texture2D m_wedge;
		private static Texture2D m_wedgeShade;
		private static Texture2D m_wedgeUp;
		private static Texture2D m_wedgeUpShade;
		private static Texture2D m_chevron;

		internal static void drawArrow(Rect button, bool up = false)
		{
			if (!Gui.repainting)
				return;

			Widgets.bakeArrows();

			if (!Theme.skin.m_graded)
			{
				Gui.drawTexture(Widgets.arrowRect(button, ArrowShape.kChevronRight, 0f), Widgets.m_chevron);
				return;
			}

			Rect wedgeRect = Widgets.arrowRect(button, ArrowShape.kWedgeRight, ArrowShape.kShadeLift);
			Gui.drawTexture(RectMath.offset(wedgeRect, 0f, -Gui.snapThickness(ArrowShape.kShadeLift)), up ? Widgets.m_wedgeUpShade : Widgets.m_wedgeShade);
			Gui.drawTexture(wedgeRect, up ? Widgets.m_wedgeUp : Widgets.m_wedge);
		}

		private static Rect arrowRect(Rect button, float right, float lift)
		{
			float x = RectMath.xMax(button) - right - ArrowShape.kWidth;

			float y = RectMath.y(button) + LayoutMath.centerOffset(RectMath.h(button) + lift, ArrowShape.kHeight);
			return RectMath.inflate(Gui.snap(RectMath.create(x, y, ArrowShape.kWidth, ArrowShape.kHeight)), ArrowShape.kMargin);
		}

		// theme release destroy all together
		private static void bakeArrows()
		{
			if (Live.alive(Widgets.m_chevron))
				return;

			float[] wedge = Widgets.arrowCoverage(Widgets.wedgeDepth);
			Widgets.m_wedge = Widgets.arrowTexture(wedge, () => Widgets.kArrowInk);
			Widgets.m_wedgeShade = Widgets.arrowTexture(wedge, () => Widgets.kArrowShade);

			float[] wedgeUp = Widgets.arrowCoverage((float fromCenter, float y) => Widgets.wedgeDepth(fromCenter, ArrowShape.kHeight - y));
			Widgets.m_wedgeUp = Widgets.arrowTexture(wedgeUp, () => Widgets.kArrowInk);
			Widgets.m_wedgeUpShade = Widgets.arrowTexture(wedgeUp, () => Widgets.kArrowShade);
			Widgets.m_chevron = Widgets.arrowTexture(Widgets.arrowCoverage(Widgets.chevronDepth), () => Theme.Text.m_secondary);
		}

		private static Texture2D arrowTexture(float[] coverage, Func<Color> source) => ThemeTint.create(ArrowShape.kTexelsW, ArrowShape.kTexelsH, coverage, source, FilterMode.Bilinear, true);

		private static float[] arrowCoverage(Func<float, float, float> depth)
		{
			float[] coverage = new float[ArrowShape.kTexelsW * ArrowShape.kTexelsH];
			for (int row = 0; row < ArrowShape.kTexelsH; row++)
			{
				// texture rows run bottom up
				float y = (ArrowShape.kTexelsH - row - 0.5f) / ArrowShape.kTexels - ArrowShape.kMargin;
				for (int column = 0; column < ArrowShape.kTexelsW; column++)
				{
					float x = (column + 0.5f) / ArrowShape.kTexels - ArrowShape.kMargin;
					coverage[row * ArrowShape.kTexelsW + column] = FastMath.clamp01(depth(FastMath.abs(x - ArrowShape.kReach), y) + 0.5f);
				}
			}
			return coverage;
		}

		// distance inside filled triangle
		private static float wedgeDepth(float fromCenter, float y) => FastMath.min(y, Widgets.slopeDistance(fromCenter, y));

		// distance inside stroke along both arms
		private static float chevronDepth(float fromCenter, float y)
		{
			float along = FastMath.clamp01((fromCenter * ArrowShape.kReach + (ArrowShape.kHeight - y) * ArrowShape.kHeight) / (ArrowShape.kReach * ArrowShape.kReach + ArrowShape.kHeight * ArrowShape.kHeight));

			float distance = VectorMath.distance2D(fromCenter - along * ArrowShape.kReach, y - ArrowShape.kHeight * (1f - along));
			return ArrowShape.kStroke * 0.5f - distance;
		}

		private static float slopeDistance(float fromCenter, float y) => (ArrowShape.kReach * ArrowShape.kHeight - fromCenter * ArrowShape.kHeight - y * ArrowShape.kReach) / VectorMath.distance2D(ArrowShape.kReach, ArrowShape.kHeight);
	}
}
