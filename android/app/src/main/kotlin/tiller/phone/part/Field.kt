package tiller.phone.part

import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.text.KeyboardActions
import androidx.compose.foundation.text.KeyboardOptions
import androidx.compose.material3.OutlinedTextField
import androidx.compose.material3.OutlinedTextFieldDefaults
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.ui.Modifier
import androidx.compose.ui.text.TextStyle
import androidx.compose.ui.text.input.ImeAction
import androidx.compose.ui.text.input.KeyboardCapitalization
import androidx.compose.ui.text.input.KeyboardType
import tiller.phone.theme.LocalPaint
import tiller.phone.theme.Words

@Composable
fun Field(
    label: String,
    text: String,
    onType: (String) -> Unit,
    modifier: Modifier = Modifier,
    example: String? = null,
    problem: String? = null,
    style: TextStyle = Words.bodyLarge,
    keyboard: KeyboardType = KeyboardType.Text,
    enter: ImeAction = ImeAction.Done,
    onEnter: () -> Unit = {},
) {
    val paint = LocalPaint.current

    OutlinedTextField(
        value = text,
        onValueChange = onType,
        modifier = modifier.fillMaxWidth(),
        textStyle = style,
        label = { Text(label) },
        placeholder = example?.let { { Text(it, style = style) } },
        supportingText = problem?.let { { Text(it) } },
        isError = problem != null,
        keyboardOptions = KeyboardOptions(KeyboardCapitalization.None, autoCorrectEnabled = false, keyboard, enter),
        keyboardActions = KeyboardActions { onEnter() },
        singleLine = true,
        shape = androidx.compose.material3.MaterialTheme.shapes.small,
        colors =
            OutlinedTextFieldDefaults.colors(
                unfocusedBorderColor = paint.border,
                unfocusedPlaceholderColor = paint.muted,
                focusedPlaceholderColor = paint.muted,
            ),
    )
}
