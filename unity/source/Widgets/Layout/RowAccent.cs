using UnityEngine;

namespace Trellis
{
	internal static partial class Widgets
	{
		private static class AccentLayout
		{
			internal const float kTintAlpha = ThemeConstants.kAlphaSubtle;
		}

		internal static void rowAccent(Rect rowRect, Color accentColor) => Widgets.rowAccent(rowRect, accentColor, AccentLayout.kTintAlpha);

		internal static void rowAccent(Rect rowRect, Color accentColor, float tintAlpha)
		{
			Gui.fillRect(rowRect, ColorMath.withAlpha(accentColor, tintAlpha));

			Theme.drawFrame(rowRect, ColorMath.withAlpha(accentColor, ThemeConstants.kAlphaEdge), Theme.borderWidth, 0f);
		}

		internal static void drawHighlight(Rect rowRect) => Gui.fillRect(rowRect, Theme.kSelectionTint);
	}
}
