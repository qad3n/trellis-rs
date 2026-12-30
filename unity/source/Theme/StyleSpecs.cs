using System;

namespace Trellis
{
	internal static class StyleSpecs
	{
		private const float kMargin = ThemeConstants.Space.kWide;

		// equal channels keep vulkan free of tint
		private static readonly StyleSpec kSkoot = new StyleSpec
		{
			m_palette = new StyleSpec.Palette
			{
				m_window = "111111",
				m_titleBar = "0C0C0C",
				m_panel = "171717",
				m_container = "171717",
				m_widget = "222222",
				m_widgetHover = "272727",
				m_widgetPressed = "1E1E1E",
				m_border = "0C0C0C",
				m_widgetBorder = "0C0C0C",
				m_text = "CDCDCD",
				m_muted = "989898",
				m_containerBorder = "0C0C0C",
				m_popupBorder = "3C3C3C",
				m_headerTitle = "CDCDCD",
				m_hoverText = "CDCDCD",
				m_scrollThumb = "414141",
				m_scrollTrack = "282828",
				m_sliderTrack = "464646",
				m_sunk = "171717",
				m_list = "232323",
				// 1A1A1A rounds up a shade when drawn
				m_picked = "191919",
				m_divider = "282828"
			},
			m_sizes = new StyleSpec.Sizes
			{
				m_titleH = 40f,
				m_tabH = 40f,
				m_tabGap = 6f,
				m_tabsTop = 13f,
				m_scrollbar = 10.5f,
				m_check = 12f,
				m_checkGap = 12f,
				m_track = 10.5f,
				m_listPad = 2f
			},
			m_block = new StyleSpec.Block
			{
				m_padX = 16f,
				m_padTop = 16f,
				m_padFoot = 12f,
				m_left = 14f,
				m_gap = 4f,
				m_lift = 8f,
				m_line = true,
				m_filled = true
			},
			m_rings = new[] { new StyleSpec.Ring("0C0C0C", 1f), new StyleSpec.Ring("3C3C3C", 1f), new StyleSpec.Ring("282828", 3f), new StyleSpec.Ring("3C3C3C", 1f) },
			m_page = VectorMath.v4(19f, 15f, 3f, 18f),
			m_reserve = 16f,
			m_dim = 1f,
			m_chipShade = 0.4f,
			m_crown = 2f,
			m_shadow = 1f,
			m_graded = true,
			m_woven = true,
			m_joined = true
		};

		private static readonly StyleSpec kTrellis = new StyleSpec
		{
			m_palette = new StyleSpec.Palette
			{
				m_window = "1B1B1B",
				m_titleBar = "141414",
				m_panel = "202020",
				m_container = "202020",
				m_widget = "303030",
				m_widgetHover = "3A3A3A",
				m_widgetPressed = "474747",
				m_border = "0D0D0D",
				m_widgetBorder = "333333",
				m_text = "ECECEC",
				m_muted = "9E9E9E",
				m_containerBorder = "606060"
			},
			m_sizes = new StyleSpec.Sizes
			{
				m_titleH = 32f,
				m_tabH = 32f,
				m_tabGap = 2f,
				m_tabsTop = 4f,
				m_scrollbar = 8f,
				m_check = 20f,
				m_checkGap = 8f,
				m_track = 4f,
				m_listPad = 4f
			},
			m_block = new StyleSpec.Block
			{
				m_padX = 12f,
				m_padTop = 18f,
				m_padFoot = 18f,
				m_left = 18f,
				m_gap = 6f,
				m_lift = 8f
			},
			m_rings = Array.Empty<StyleSpec.Ring>(),
			m_page = VectorMath.v4(StyleSpecs.kMargin, StyleSpecs.kMargin, StyleSpecs.kMargin, StyleSpecs.kMargin),
			m_dim = 0.72f,
			m_chipShade = 0.62f,
			m_shadow = 0.7f,
			m_rule = true
		};

		// row order follows ThemeStyle
		private static readonly StyleSpec[] kSpecs = new[] { StyleSpecs.kSkoot, StyleSpecs.kTrellis };

		internal static StyleSpec of(ThemeStyle style)
		{
			int index = (int)style;
			return index >= 0 && index < StyleSpecs.kSpecs.Length ? StyleSpecs.kSpecs[index] : StyleSpecs.kSkoot;
		}
	}
}
