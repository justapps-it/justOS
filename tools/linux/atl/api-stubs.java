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

// Organic Maps and the AndroidX views it uses: methods that subclasses
// call through super (the state, accessibility and focus hooks) and the
// elevation of a view, which GTK does not draw.
@@ android/view/View.java
	public void addFocusables(java.util.ArrayList<View> views, int direction, int focusableMode) {}
	public void addTouchables(java.util.ArrayList<View> views) {}
	public android.view.accessibility.AccessibilityNodeInfo createAccessibilityNodeInfo() { return null; }
	public WindowInsets dispatchApplyWindowInsets(WindowInsets insets) { return insets; }
	public boolean dispatchKeyShortcutEvent(KeyEvent event) { return false; }
	public boolean dispatchPopulateAccessibilityEvent(android.view.accessibility.AccessibilityEvent event) { return false; }
	public void drawableHotspotChanged(float x, float y) {}
	public CharSequence getAccessibilityPaneTitle() { return null; }
	public android.graphics.Rect getClipBounds() { return null; }
	public CharSequence getStateDescription() { return null; }
	public boolean hasOverlappingRendering() { return true; }
	public boolean isAccessibilityHeading() { return false; }
	public boolean isOpaque() { return false; }
	public boolean isScreenReaderFocusable() { return false; }
	protected void onFocusChanged(boolean gainFocus, int direction, android.graphics.Rect previouslyFocusedRect) {}
	public void onInitializeAccessibilityEvent(android.view.accessibility.AccessibilityEvent event) {}
	public void onInitializeAccessibilityNodeInfo(android.view.accessibility.AccessibilityNodeInfo info) {}
	public boolean onKeyUp(int keyCode, KeyEvent event) { return false; }
	public void onPopulateAccessibilityEvent(android.view.accessibility.AccessibilityEvent event) {}
	protected void onRestoreInstanceState(android.os.Parcelable state) {}
	protected android.os.Parcelable onSaveInstanceState() { return AbsSavedState.EMPTY_STATE; }
	public boolean onHoverEvent(MotionEvent event) { return false; }
	protected void onWindowVisibilityChanged(int visibility) {}
	protected boolean verifyDrawable(android.graphics.drawable.Drawable who) { return false; }
	protected boolean fitSystemWindows(android.graphics.Rect insets) { return false; }
	public void onRtlPropertiesChanged(int layoutDirection) {}
	public void onWindowSystemUiVisibilityChanged(int visible) {}
	public void onVisibilityAggregated(boolean isVisible) {}
	public void sendAccessibilityEventUnchecked(android.view.accessibility.AccessibilityEvent event) {}
	public void setFrameContentVelocity(float pixelsPerSecond) {}
	public void setLeftTopRightBottom(int left, int top, int right, int bottom) { layout(left, top, right, bottom); }
	public void setScreenReaderFocusable(boolean screenReaderFocusable) {}
	public void setStateDescription(CharSequence stateDescription) {}
	public void setTransitionAlpha(float alpha) {}
	public void setTransitionVisibility(int visibility) {}
	public void setZ(float z) {}
	public float getZ() { return 0; }
	public void transformMatrixToLocal(android.graphics.Matrix matrix) {}
@@ android/view/ViewGroup.java
	public void dispatchFreezeSelfOnly(android.util.SparseArray<android.os.Parcelable> container) {}
	public void dispatchThawSelfOnly(android.util.SparseArray<android.os.Parcelable> container) {}
	protected int getChildDrawingOrder(int childCount, int drawingPosition) { return drawingPosition; }
	public boolean onRequestFocusInDescendants(int direction, android.graphics.Rect previouslyFocusedRect) { return false; }
	public boolean requestChildRectangleOnScreen(View child, android.graphics.Rect rectangle, boolean immediate) { return false; }
	public void setChildrenDrawingCacheEnabled(boolean enabled) {}
	public void suppressLayout(boolean suppress) {}
	public View focusSearch(View focused, int direction) { return null; }
@@ android/app/Activity.java
	public void addContentView(View view, ViewGroup.LayoutParams params) { ((ViewGroup)getWindow().getDecorView()).addView(view, params); }
	public boolean dispatchKeyShortcutEvent(KeyEvent event) { return false; }
	public void dump(String prefix, java.io.FileDescriptor fd, java.io.PrintWriter writer, String[] args) {}
	public boolean navigateUpTo(Intent upIntent) { finish(); return true; }
	public boolean shouldUpRecreateTask(Intent targetIntent) { return false; }
	public void onCreateContextMenu(android.view.ContextMenu menu, View v, android.view.ContextMenu.ContextMenuInfo menuInfo) {}
	public boolean onGenericMotionEvent(android.view.MotionEvent event) { return false; }
	public boolean onKeyDown(int keyCode, KeyEvent event) { if (keyCode == KeyEvent.KEYCODE_BACK) { onBackPressed(); return true; } return false; }
	public boolean onKeyUp(int keyCode, KeyEvent event) { return false; }
	public void onMultiWindowModeChanged(boolean isInMultiWindowMode, Configuration newConfig) {}
	public void onPictureInPictureModeChanged(boolean isInPictureInPictureMode, Configuration newConfig) {}
	protected void onRestoreInstanceState(Bundle savedInstanceState) {}
	protected void onTitleChanged(CharSequence title, int color) {}
	public void onTrimMemory(int level) {}
	public void onUserInteraction() {}
	public void openOptionsMenu() {}
	public void setShowWhenLocked(boolean showWhenLocked) {}
	public void startIntentSenderForResult(android.content.IntentSender intent, int requestCode, Intent fillInIntent, int flagsMask, int flagsValues, int extraFlags) {}
@@ android/widget/TextView.java
	public void beginBatchEdit() {}
	public void endBatchEdit() {}
	public int getAutoSizeTextType() { return 0; }
	public int getAutoSizeMinTextSize() { return -1; }
	public int getAutoSizeMaxTextSize() { return -1; }
	public int[] getAutoSizeTextAvailableSizes() { return new int[0]; }
	public void setAutoSizeTextTypeWithDefaults(int autoSizeTextType) {}
	public void setAutoSizeTextTypeUniformWithConfiguration(int autoSizeMinTextSize, int autoSizeMaxTextSize, int autoSizeStepGranularity, int unit) {}
	public ActionMode.Callback getCustomSelectionActionModeCallback() { return null; }
	public int getOffsetForPosition(float x, float y) { return 0; }
	public java.util.Locale getTextLocale() { return java.util.Locale.getDefault(); }
	public void setTextLocale(java.util.Locale locale) {}
	public void setTextLocales(android.os.LocaleList locales) {}
	public float getTextScaleX() { return 1.0f; }
	public void setTextScaleX(float size) {}
	public boolean isHorizontallyScrollable() { return false; }
	protected void onTextChanged(CharSequence text, int start, int lengthBefore, int lengthAfter) {}
	public void setCompoundDrawableTintMode(android.graphics.PorterDuff.Mode tintMode) {}
	public void setFirstBaselineToTopHeight(int firstBaselineToTopHeight) {}
	public void setLastBaselineToBottomHeight(int lastBaselineToBottomHeight) {}
	public boolean setFontVariationSettings(String fontVariationSettings) { return true; }
	public void setLineHeight(int unit, float lineHeight) {}
	public void setMaxEms(int maxEms) {}
	public void setMinEms(int minEms) {}
	public ColorStateList getHintTextColors() { return ColorStateList.valueOf(0x80000000); }
@@ android/content/Context.java
	public boolean bindService(Intent service, int flags, java.util.concurrent.Executor executor, ServiceConnection conn) { return bindService(service, conn, flags); }
	public Context createAttributionContext(String attributionTag) { return this; }
	public boolean deleteFile(String name) { return new File(getFilesDir(), name).delete(); }
	public File getCodeCacheDir() { File dir = new File(getCacheDir(), "code_cache"); dir.mkdirs(); return dir; }
	public java.util.concurrent.Executor getMainExecutor() { final android.os.Handler handler = new android.os.Handler(getMainLooper()); return new java.util.concurrent.Executor() { public void execute(Runnable r) { handler.post(r); } }; }
	public String getOpPackageName() { return getPackageName(); }
	public String getSystemServiceName(Class<?> serviceClass) { return null; }
	public Intent registerReceiver(BroadcastReceiver receiver, IntentFilter filter, int flags) { return registerReceiver(receiver, filter); }
	public void startActivities(Intent[] intents, android.os.Bundle options) { for (Intent intent : intents) startActivity(intent); }
	public ComponentName startForegroundService(Intent service) { return startService(service); }
@@ android/graphics/drawable/Drawable.java
	public void applyTheme(Theme t) {}
	public boolean canApplyTheme() { return false; }
	public int getAlpha() { return 0xFF; }
	public Rect getDirtyBounds() { return getBounds(); }
	public void getHotspotBounds(Rect outRect) { outRect.set(getBounds()); }
	public int getOpacity() { return android.graphics.PixelFormat.TRANSLUCENT; }
	public android.graphics.Insets getOpticalInsets() { return android.graphics.Insets.NONE; }
	public void getOutline(android.graphics.Outline outline) {}
	public android.graphics.Region getTransparentRegion() { return null; }
	public void inflate(Resources r, XmlPullParser parser, AttributeSet attrs, Theme theme) throws XmlPullParserException, IOException {}
	public void inflate(Resources r, XmlPullParser parser, AttributeSet attrs) throws XmlPullParserException, IOException { inflate(r, parser, attrs, null); }
	public boolean isAutoMirrored() { return false; }
	protected boolean onLevelChange(int level) { return false; }
	public static int resolveOpacity(int op1, int op2) { if (op1 == op2) return op1; if (op1 == android.graphics.PixelFormat.UNKNOWN || op2 == android.graphics.PixelFormat.UNKNOWN) return android.graphics.PixelFormat.UNKNOWN; if (op1 == android.graphics.PixelFormat.TRANSLUCENT || op2 == android.graphics.PixelFormat.TRANSLUCENT) return android.graphics.PixelFormat.TRANSLUCENT; if (op1 == android.graphics.PixelFormat.TRANSPARENT || op2 == android.graphics.PixelFormat.TRANSPARENT) return android.graphics.PixelFormat.TRANSPARENT; return android.graphics.PixelFormat.OPAQUE; }
@@ android/graphics/drawable/LayerDrawable.java
	public int getLayerGravity(int index) { return 0; }
	public int getLayerWidth(int index) { return -1; }
	public int getLayerHeight(int index) { return -1; }
	public void setLayerSize(int index, int w, int h) {}
	public int getLayerInsetLeft(int index) { return 0; }
	public int getLayerInsetTop(int index) { return 0; }
	public int getLayerInsetRight(int index) { return 0; }
	public int getLayerInsetBottom(int index) { return 0; }
	public int getLayerInsetStart(int index) { return 0; }
	public int getLayerInsetEnd(int index) { return 0; }
	public void setLayerInsetLeft(int index, int l) {}
	public void setLayerInsetTop(int index, int t) {}
	public void setLayerInsetRight(int index, int r) {}
	public void setLayerInsetBottom(int index, int b) {}
	public void setLayerInsetStart(int index, int s) {}
	public void setLayerInsetEnd(int index, int e) {}
@@ android/view/ViewGroup.java
	public void removeViews(int start, int count) { for (int i = start + count - 1; i >= start; i--) removeViewAt(i); }
	public void removeViewsInLayout(int start, int count) { for (int i = start + count - 1; i >= start; i--) removeViewInLayout(getChildAt(i)); }
	public ActionMode startActionModeForChild(View originalView, ActionMode.Callback callback, int type) { return null; }
	protected int computeHorizontalScrollOffset() { return 0; }
@@ android/view/animation/Animation.java
	public static final int INFINITE = -1;
	public static final int RESTART = 1;
	public static final int REVERSE = 2;
	public static final int ABSOLUTE = 0;
	public static final int RELATIVE_TO_SELF = 1;
	public static final int RELATIVE_TO_PARENT = 2;
	public boolean getTransformation(long currentTime, Transformation outTransformation) { return false; }
	public boolean getTransformation(long currentTime, Transformation outTransformation, float scale) { return false; }
	public long getDuration() { return 0; }
	public boolean hasEnded() { return true; }
