// Methods of Android's API that ATL's api-impl (src/api-impl) lacks and
// that real apps call, added by apistubs.py before api-impl is compiled.
// A block starts with "@@ <file under src/api-impl>"; each member below it
// is added to the file's top-level class unless the class already has a
// method of that name with that first parameter type (or with none).

@@ android/view/Window.java
	public void setExitTransition(android.transition.Transition transition) {}
	public void setReenterTransition(android.transition.Transition transition) {}
	public android.transition.Transition getExitTransition() { return null; }
	public android.transition.Transition getReenterTransition() { return null; }
	public android.transition.Transition getReturnTransition() { return null; }
	public android.transition.Transition getSharedElementReturnTransition() { return new android.transition.Transition(); }
	public void setAllowEnterTransitionOverlap(boolean allow) {}
	public void setAllowReturnTransitionOverlap(boolean allow) {}
	public boolean getAllowEnterTransitionOverlap() { return true; }
	public boolean getAllowReturnTransitionOverlap() { return true; }
	public void setSharedElementsUseOverlay(boolean sharedElementsUseOverlay) {}
	public boolean getSharedElementsUseOverlay() { return true; }
	public void setTransitionBackgroundFadeDuration(long fadeDurationMillis) {}
	public long getTransitionBackgroundFadeDuration() { return 300; }
