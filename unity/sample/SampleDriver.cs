using System;
using UnityEngine;

namespace TrellisSample
{
	public class SampleDriver : MonoBehaviour
	{
		public SampleDriver(IntPtr pointer) : base(pointer)
		{
		}

		private void Update()
		{
			if (Input.GetKeyDown(SampleMenu.kToggleKey))
				MenuHost.toggle();

			MenuHost.showPage(0, MenuHost.windowRect);
			MenuHost.update(MenuHost.windowRect, true);
		}

		private void OnGUI()
		{
			MenuHost.cacheInput();
			MenuHost.onGUI();
		}
	}
}
