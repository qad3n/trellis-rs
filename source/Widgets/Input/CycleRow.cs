using UnityEngine;

namespace Trellis
{
	internal static partial class Widgets
	{
		internal static bool drawCycle(ref float y, float w, string label, string display, string tooltip = null)
		{
			RowFlow.Scope row = Widgets.beginRow(ref y, RowPrefix.kDropdown, label);

			float offsetX = MenuHost.m_blockOffset.x;

			float offsetY = MenuHost.m_blockOffset.y;

			Rect rowRect = RectMath.create(offsetX, offsetY + y, w, MenuHost.kFieldH);

			bool rowHovered = Widgets.hoverRow(rowRect, tooltip);

			UiText.fittedLabel(RectMath.create(offsetX, offsetY + y, MenuHost.kLabelW, MenuHost.kFieldH), UiText.bold(label), Widgets.labelStyle(rowHovered), TextAnchor.MiddleLeft);

			Rect buttonRect = RectMath.create(offsetX + MenuHost.kLabelW, offsetY + y, w - MenuHost.kLabelW, MenuHost.kFieldH);

			bool clicked = Widgets.scrollButton(buttonRect, display, Theme.dropdownButton);

			Widgets.drawArrow(buttonRect);

			y += MenuHost.kFieldH + Widgets.kFieldGap;

			Widgets.endRow(ref y, ref row);
			return clicked;
		}
	}
}
