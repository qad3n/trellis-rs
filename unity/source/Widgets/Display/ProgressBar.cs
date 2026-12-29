using UnityEngine;

namespace Trellis
{
	internal static partial class Widgets
	{
		private static class BarLayout
		{
			internal const float kHeight = 8f;
			internal const float kMinFill = 1f;
			internal const float kBusyFraction = 0.3f;
			internal const float kRest = 0.5f;
			// seconds there and back
			internal const float kSweep = 1.8f;
			internal const int kFillSalt = 0x9B0F;
		}

		internal static float barHeight => BarLayout.kHeight;

		internal static void drawProgress(string key, Rect area, float ratio, bool indeterminate)
		{
			float from = indeterminate ? Widgets.busyStart : 0f;
			float to = indeterminate ? from + BarLayout.kBusyFraction : Widgets.shownRatio(key, area, ratio);
			if (Theme.skin.m_graded)
			{
				Theme.drawTrack(area, from, to, 0f, false);
				return;
			}

			Theme.drawBlock(area);

			float w = RectMath.w(area);
			Rect fill = RectMath.create(RectMath.x(area) + w * from, RectMath.y(area), w * (to - from), RectMath.h(area));
			if (RectMath.w(fill) < BarLayout.kMinFill)
				return;

			Theme.drawBox(fill, Theme.m_accent, ColorMath.kTransparent, Theme.cornerR, 0f);
		}

		private static float shownRatio(string key, Rect area, float ratio)
		{
			int id = unchecked(key.GetHashCode() * Widgets.kKeyMix) ^ BarLayout.kFillSalt;
			return MenuAnimation.displayed(id, FastMath.clamp01(ratio), false, RectMath.w(area));
		}

		private static float busyStart
		{
			get
			{
				bool moving = MenuAnimation.enabled && !AnimationConfig.ReducedMotion;
				float share = moving ? EasingMath.pulseSine(Gui.unscaledTime, 1f / BarLayout.kSweep) : BarLayout.kRest;
				return (1f - BarLayout.kBusyFraction) * share;
			}
		}
	}
}
