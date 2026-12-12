/* libatl_extra.so: native methods that ATL's api-impl patch adds and
 * the packaged libtranslation_layer_main.so does not have. TextView
 * loads it with System.loadLibrary, under the class loader that holds
 * ATL's own library, so ART finds these methods here. Only GTK calls:
 * GTK is already loaded in the process. */
#include <gtk/gtk.h>
#include <jni.h>

/* The label of a TextView's widget (a box with the label and the
 * compound drawables), or of a Button's (its box is the button's
 * child); NULL for other widgets (EditText's). */
static GtkLabel *find_label(GtkWidget *widget)
{
	if (GTK_IS_BUTTON(widget))
		widget = gtk_button_get_child(GTK_BUTTON(widget));
	if (!widget)
		return NULL;
	if (GTK_IS_LABEL(widget))
		return GTK_LABEL(widget);
	for (GtkWidget *child = gtk_widget_get_first_child(widget); child; child = gtk_widget_get_next_sibling(child))
		if (GTK_IS_LABEL(child))
			return GTK_LABEL(child);
	return NULL;
}

/* Android's Gravity: the horizontal bits are 0x07 (START and END add
 * 0x800000), the vertical bits 0x70. */
JNIEXPORT void JNICALL Java_android_widget_TextView_native_1setGravity(JNIEnv *env, jobject this, jlong widget_ptr, jint gravity)
{
	GtkLabel *label = widget_ptr ? find_label(GTK_WIDGET((void *)(intptr_t)widget_ptr)) : NULL;
	float xalign = 0.f, yalign = 0.f;
	GtkJustification justify = GTK_JUSTIFY_LEFT;

	if (!label)
		return;
	gboolean rtl = gtk_widget_get_direction(GTK_WIDGET(label)) == GTK_TEXT_DIR_RTL;

	switch (gravity & 0x07) {
		case 0x01: /* CENTER_HORIZONTAL */
			xalign = 0.5f;
			justify = GTK_JUSTIFY_CENTER;
			break;
		case 0x05: /* RIGHT or END */
			xalign = ((gravity & 0x800000) && rtl) ? 0.f : 1.f;
			justify = xalign ? GTK_JUSTIFY_RIGHT : GTK_JUSTIFY_LEFT;
			break;
		case 0x03: /* LEFT or START */
			xalign = ((gravity & 0x800000) && rtl) ? 1.f : 0.f;
			justify = xalign ? GTK_JUSTIFY_RIGHT : GTK_JUSTIFY_LEFT;
			break;
	}
	switch (gravity & 0x70) {
		case 0x10: /* CENTER_VERTICAL */
			yalign = 0.5f;
			break;
		case 0x50: /* BOTTOM */
			yalign = 1.f;
			break;
	}
	gtk_label_set_xalign(label, xalign);
	gtk_label_set_yalign(label, yalign);
	gtk_label_set_justify(label, justify);
	gtk_widget_set_hexpand(GTK_WIDGET(label), TRUE);
}
