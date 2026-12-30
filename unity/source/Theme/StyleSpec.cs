using UnityEngine;

namespace Trellis
{
	internal sealed class StyleSpec
	{
		internal sealed class Palette
		{
			internal string m_window;
			internal string m_titleBar;
			internal string m_panel;
			internal string m_container;
			internal string m_widget;
			internal string m_widgetHover;
			internal string m_widgetPressed;
			internal string m_border;
			internal string m_widgetBorder;
			internal string m_text;
			internal string m_muted;
			// accent shades without these
			internal string m_containerBorder;
			internal string m_popupBorder;
			internal string m_headerTitle;
			internal string m_hoverText;
			internal string m_scrollThumb;
			// title bar colour without
			internal string m_scrollTrack;
			internal string m_sliderTrack;
			// title bar colour without
			internal string m_sunk;
			// sunk colour without
			internal string m_list;
			// accent tint without
			internal string m_picked;
			// accent tint without
			internal string m_divider;
		}

		internal sealed class Sizes
		{
			internal float m_titleH;
			internal float m_tabH;
			internal float m_tabGap;
			internal float m_tabsTop;
			internal float m_scrollbar;
			internal float m_check;
			internal float m_checkGap;
			internal float m_track;
			internal float m_listPad;
		}

		internal sealed class Block
		{
			internal float m_padX;
			internal float m_padTop;
			internal float m_padFoot;
			internal float m_left;
			internal float m_gap;
			internal float m_lift;
			internal bool m_line;
			internal bool m_filled;
		}

		internal readonly struct Ring
		{
			internal readonly Color m_color;
			internal readonly float m_width;

			internal Ring(string hex, float width)
			{
				m_color = ColorHex.parse(hex);
				m_width = width;
			}
		}

		internal Palette m_palette;
		internal Sizes m_sizes;
		internal Block m_block;
		internal Ring[] m_rings;
		// left top right bottom
		internal Vector4 m_page;
		internal float m_reserve;
		internal float m_dim;
		internal float m_chipShade;
		internal float m_crown;
		internal float m_shadow;
		// gradients and edges on controls
		internal bool m_graded;
		internal bool m_woven;
		internal bool m_joined;
		internal bool m_rule;
	}
}
