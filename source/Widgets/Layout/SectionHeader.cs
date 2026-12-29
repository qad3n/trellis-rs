using System.Collections.Generic;
using UnityEngine;

namespace Trellis
{
	internal static partial class Widgets
	{
		internal static class SectionLayout
		{
			internal const float kH = 22f;
			internal const float kPadX = 10f;
			internal const float kBottomGap = ThemeConstants.Space.kSnug;
			internal const float kRuleGap = 10f;
			internal const float kRuleH = 1f;
			internal const float kTrailingShare = 0.55f;
		}

		private static class DisclosureLayout
		{
			internal const float kH = 20f;
			internal const float kCaretInset = 1f;
			internal const float kCaretBox = 10f;
			internal const float kCaretGap = ThemeConstants.Space.kSnug;
			internal const float kTrailingGap = ThemeConstants.Space.kBase;
			internal const float kBottomGap = ThemeConstants.Space.kSnug;
			internal const float kInsetPad = ThemeConstants.Space.kBase;
			internal const float kHoverEpsilon = 0.001f;
			internal const float kArrowRoom = 20f;
			internal const float kOpenMark = 0.5f;
		}

		private static readonly Dictionary<string, string> kUpperHeaders = new Dictionary<string, string>();

		private static float disclosureH => Theme.skin.m_graded ? MenuHost.kFieldH : DisclosureLayout.kH;
		private static float disclosureHeight => Widgets.disclosureH + DisclosureLayout.kBottomGap;

		internal static void drawSection(ref float y, float w, string text, string tooltip = null, string trailing = null)
		{
			if (MenuHost.takeTitle(y, out Rect box))
			{
				Widgets.drawLegend(box, text, tooltip, trailing);
				return;
			}

			RowFlow.Scope row = Widgets.beginRow(ref y, RowPrefix.kHeader, null);

			Widgets.sectionAt(RectMath.create(MenuHost.m_blockOffset.x, MenuHost.m_blockOffset.y + y, w, SectionLayout.kH), text, tooltip, trailing);

			y += SectionLayout.kH + SectionLayout.kBottomGap;

			Widgets.endRow(ref y, ref row);
		}

		internal static void sectionAt(Rect rect, string text, string tooltip = null, string trailing = null)
		{
			bool hovered = MenuHost.hoverTooltip(rect, tooltip);

			float trailingW = Widgets.trailingWidth(rect, trailing);
			if (ThemeConfig.TacticalHeaders)
				Widgets.drawTactical(RectMath.create(RectMath.x(rect), RectMath.y(rect), RectMath.w(rect) - trailingW, RectMath.h(rect)), text, hovered);
			else
			{
				Theme.drawBar(rect, hovered);

				// title share left edge with fold title
				float padX = Theme.skin.m_graded ? 0f : SectionLayout.kPadX;
				UiText.fittedLabel(RectMath.create(RectMath.x(rect) + padX, RectMath.y(rect), RectMath.w(rect) - padX - trailingW, RectMath.h(rect)), text, Theme.sectionHeader, TextAnchor.MiddleLeft);
			}

			if (trailingW > 0f)
				UiText.ellipsizedLabel(RectMath.create(RectMath.xMax(rect) - trailingW, RectMath.y(rect), trailingW - SectionLayout.kPadX, RectMath.h(rect)), trailing, Theme.valueLabel, TextAnchor.MiddleRight);
		}

		// title set into top line of box
		internal static void drawLegend(Rect box, string text, string tooltip = null, string trailing = null)
		{
			StyleSpec.Block look = Theme.skin.m_block;
			float room = RectMath.w(box) - look.m_left * 2f;
			float left = RectMath.x(box) + look.m_left;
			float top = RectMath.y(box) - SectionLayout.kH * 0.5f;
			float trailingW = string.IsNullOrEmpty(trailing) ? 0f : FastMath.min(UiText.measuredWidth(Theme.valueLabel, trailing), room * SectionLayout.kTrailingShare);
			float textW = FastMath.min(UiText.measuredWidth(Theme.legend, text), room - trailingW - (trailingW > 0f ? look.m_gap * 2f : 0f));

			Rect textRect = RectMath.create(left, top, textW, SectionLayout.kH);
			bool hovered = MenuHost.hoverTooltip(textRect, tooltip);

			if (!Gui.repainting)
				return;

			Theme.cutBlock(box, left - look.m_gap, textW + look.m_gap * 2f);

			if (Theme.skin.m_graded)
				Gui.drawShadow(textRect, UiText.ellipsize(Theme.legend, text, textW), Theme.legend, ColorMath.fade(ColorMath.kBlack, Gui.color.a));
			UiText.ellipsizedLabel(textRect, text, hovered ? Theme.legendHover : Theme.legend, TextAnchor.MiddleLeft);

			if (trailingW <= 0f)
				return;

			float trailingX = left + room - trailingW;
			Theme.cutBlock(box, trailingX - look.m_gap, trailingW + look.m_gap * 2f);

			UiText.ellipsizedLabel(RectMath.create(trailingX, top, trailingW, SectionLayout.kH), trailing, Theme.valueLabel, TextAnchor.MiddleRight);
		}

		// box drawn after rows give its height
		internal static void drawFieldset(Rect box, string legend)
		{
			if (Gui.repainting)
				Theme.drawOutline(box, Theme.fieldsetEdge);
			Widgets.drawLegend(box, legend);
		}

		internal static MenuAnimation.SectionScope beginDisclosure(ref float y, ref float w, string animId, string text, ref bool expanded, string bodyKey, bool locked = false, string trailing = null)
		{
			RowFlow.Scope row = Widgets.beginRow(ref y, RowPrefix.kDisclosure, animId);

			Widgets.beginDisabled(locked);

			Rect headerRect = RectMath.create(MenuHost.m_blockOffset.x, MenuHost.m_blockOffset.y + y, w, Widgets.disclosureH);
			if (Widgets.drawCollapsible(headerRect, animId, text, expanded && !locked, trailing))
				expanded = !expanded;

			Widgets.endDisabled();

			y += Widgets.disclosureHeight;

			Widgets.endRow(ref y, ref row);

			MenuAnimation.SectionScope body = MenuAnimation.beginSection(ref y, bodyKey, expanded && !locked);
			if (body.m_render)
			{
				Widgets.beginInset(y, ref w, body);

				y += Widgets.kFieldGap;
			}
			return body;
		}

		// indent come off before clip pop
		internal static void endDisclosure(ref float y, ref float w, MenuAnimation.SectionScope body)
		{
			if (body.m_render)
			{
				Widgets.endInset(ref w);

				y += Widgets.kFieldGap;
			}

			MenuAnimation.endSection(ref y, body);
		}

		// widgetId outside block pass never ease
		internal static bool drawCollapsible(Rect rect, string animId, string text, bool expanded, string trailing = null)
		{
			Rect row = Theme.skin.m_graded ? rect : RectMath.create(RectMath.x(rect), RectMath.y(rect), RectMath.w(rect), DisclosureLayout.kH);

			bool hovered = Widgets.hovering(row);

			float open = MenuAnimation.disclosureProgress(animId, expanded);

			float hoverT = MenuAnimation.disclosureHover(animId, hovered);
			if (Gui.repainting)
				Widgets.drawDisclosure(row, text, trailing, open, hoverT);
			return hovered && MenuHost.mouseDown0;
		}

		private static void drawDisclosure(Rect row, string text, string trailing, float open, float hoverT)
		{
			if (Theme.skin.m_graded)
			{
				Widgets.drawFold(row, text, trailing, open, hoverT);
				return;
			}

			if (hoverT > DisclosureLayout.kHoverEpsilon)
				Widgets.drawFaded(row, Theme.accentFaint, hoverT);

			string title = UiText.bold(text);

			float lit = FastMath.max(open, hoverT);

			Rect caretRect = RectMath.create(RectMath.x(row) + DisclosureLayout.kCaretInset, RectMath.y(row) + LayoutMath.centerOffset(RectMath.h(row), DisclosureLayout.kCaretBox), DisclosureLayout.kCaretBox, DisclosureLayout.kCaretBox);
			Widgets.drawCaret(caretRect, open, lit);

			float trailingW = string.IsNullOrEmpty(trailing) ? 0f : FastMath.min(UiText.measuredWidth(Theme.valueLabel, trailing), RectMath.w(row) * SectionLayout.kTrailingShare) + DisclosureLayout.kTrailingGap;

			float labelX = RectMath.xMax(caretRect) + DisclosureLayout.kCaretGap;

			float labelW = FastMath.max(0f, FastMath.min(UiText.measuredWidth(Theme.valueLabel, title), RectMath.xMax(row) - trailingW - labelX));

			Rect labelRect = RectMath.create(labelX, RectMath.y(row), labelW, RectMath.h(row));
			UiText.fittedLabel(labelRect, title, Theme.valueLabel, TextAnchor.MiddleLeft);

			if (lit > DisclosureLayout.kHoverEpsilon)
			{
				Color prev = Gui.color;
				Gui.color = ColorMath.fade(prev, lit);

				UiText.fittedLabel(labelRect, title, Theme.valueLit, TextAnchor.MiddleLeft);

				Gui.color = prev;
			}

			if (trailingW > 0f)
				UiText.ellipsizedLabel(RectMath.create(RectMath.xMax(row) - trailingW + DisclosureLayout.kTrailingGap, RectMath.y(row), trailingW - DisclosureLayout.kTrailingGap, RectMath.h(row)), trailing, Theme.valueLabel, TextAnchor.MiddleRight);
		}

		private static void drawFold(Rect row, string text, string trailing, float open, float hoverT)
		{
			Theme.drawFold(row, hoverT);

			Widgets.drawArrow(row, open > DisclosureLayout.kOpenMark);

			Rect inner = RectMath.minMax(RectMath.x(row) + Theme.dropdownInset, RectMath.y(row), RectMath.xMax(row) - DisclosureLayout.kArrowRoom, RectMath.yMax(row));

			float trailingW = string.IsNullOrEmpty(trailing) ? 0f : FastMath.min(UiText.measuredWidth(Theme.valueLabel, trailing), RectMath.w(inner) * SectionLayout.kTrailingShare);
			if (trailingW > 0f)
				UiText.ellipsizedLabel(RectMath.create(RectMath.xMax(inner) - trailingW, RectMath.y(inner), trailingW, RectMath.h(inner)), trailing, Theme.valueLabel, TextAnchor.MiddleRight);

			float labelW = RectMath.w(inner) - trailingW - (trailingW > 0f ? DisclosureLayout.kTrailingGap : 0f);
			UiText.ellipsizedLabel(RectMath.create(RectMath.x(inner), RectMath.y(inner), labelW, RectMath.h(inner)), text, Theme.valueLit, TextAnchor.MiddleLeft);
		}

		private static void beginInset(float y, ref float w, in MenuAnimation.SectionScope body)
		{
			float insetH = MenuAnimation.fullHeight(body) - Widgets.kFieldGap;
			if (insetH > 0f)
				Theme.drawInset(RectMath.create(MenuHost.m_blockOffset.x, MenuHost.m_blockOffset.y + y, w, insetH));

			Widgets.indentBody(ref w, DisclosureLayout.kInsetPad);

			w -= DisclosureLayout.kInsetPad;
		}

		private static void endInset(ref float w)
		{
			w += DisclosureLayout.kInsetPad;

			Widgets.indentBody(ref w, -DisclosureLayout.kInsetPad);
		}

		private static void indentBody(ref float w, float indent)
		{
			MenuHost.m_blockOffset.x += indent;
			w -= indent;
		}

		private static float trailingWidth(Rect rect, string trailing)
		{
			if (string.IsNullOrEmpty(trailing))
				return 0f;

			return FastMath.min(UiText.measuredWidth(Theme.valueLabel, trailing), RectMath.w(rect) * SectionLayout.kTrailingShare) + SectionLayout.kPadX + SectionLayout.kRuleGap;
		}

		private static void drawTactical(Rect rect, string text, bool hovered)
		{
			if (!Gui.repainting)
				return;

			string upper = UiText.cachedMarkup(Widgets.kUpperHeaders, text, string.Empty, string.Empty, true);

			GUIStyle style = hovered ? Theme.tacticalHover : Theme.tacticalHeader;

			float labelW = FastMath.min(UiText.measuredWidth(style, upper), RectMath.w(rect));
			UiText.fittedLabel(RectMath.create(RectMath.x(rect), RectMath.y(rect), labelW, RectMath.h(rect)), upper, style, TextAnchor.MiddleLeft);

			float ruleX = RectMath.x(rect) + labelW + SectionLayout.kRuleGap;

			float ruleW = RectMath.xMax(rect) - ruleX;
			if (!(ruleW > 0f))
				return;

			float ruleY = RectMath.y(rect) + (RectMath.h(rect) - SectionLayout.kRuleH) * 0.5f;
			Gui.drawStroke(RectMath.create(ruleX, ruleY, ruleW, SectionLayout.kRuleH), Theme.divider);
		}

		private static void drawCaret(Rect rect, float open, float hoverT)
		{
			Texture2D caret = Theme.disclosureCaret(open, false);
			if (Live.alive(caret))
				Gui.drawSnapped(rect, caret);

			if (hoverT <= DisclosureLayout.kHoverEpsilon)
				return;

			Texture2D hoverCaret = Theme.disclosureCaret(open, true);
			if (!Live.alive(hoverCaret))
				return;

			Widgets.drawFaded(rect, hoverCaret, hoverT);
		}
	}
}
