package org.quitlock.testapp.keyboard;

import android.inputmethodservice.InputMethodService;
import android.view.View;
import android.view.inputmethod.EditorInfo;
import android.view.inputmethod.InputConnection;
import android.widget.TextView;

/** Types 7319 into an empty field as soon as it opens, so a test needs no keys to press. */
public class Keyboard extends InputMethodService {
    @Override
    public View onCreateInputView() {
        TextView view = new TextView(this);
        view.setText("Test keyboard");
        view.setMinHeight(200);
        return view;
    }

    /** Opens on an emulator too, which says it has a keyboard of its own. */
    @Override
    public boolean onEvaluateInputViewShown() {
        super.onEvaluateInputViewShown();
        return true;
    }

    @Override
    public void onStartInputView(EditorInfo info, boolean restarting) {
        InputConnection field = getCurrentInputConnection();
        // Android may start it twice for one field; the second time there is text.
        CharSequence before = field == null ? null : field.getTextBeforeCursor(1, 0);
        if (before != null && before.length() == 0) field.commitText("7319", 1);
    }
}
