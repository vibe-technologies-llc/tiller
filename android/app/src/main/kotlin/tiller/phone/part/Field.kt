package tiller.phone.part

import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.text.KeyboardActions
import androidx.compose.foundation.text.KeyboardOptions
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.OutlinedTextField
import androidx.compose.material3.OutlinedTextFieldDefaults
import androidx.compose.material3.Text
import androidx.compose.material3.TextFieldColors
import androidx.compose.runtime.Composable
import androidx.compose.ui.Modifier
import androidx.compose.ui.text.TextStyle
import androidx.compose.ui.text.input.ImeAction
import androidx.compose.ui.text.input.KeyboardCapitalization
import androidx.compose.ui.text.input.KeyboardType
import androidx.compose.ui.text.input.TextFieldValue
import androidx.compose.ui.text.style.TextOverflow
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
    OutlinedTextField(
        value = text,
        onValueChange = onType,
        modifier = modifier.fillMaxWidth(),
        textStyle = style,
        label = { Text(label) },
        placeholder = example?.let { { Text(it, style = style) } },
        supportingText = problem?.let { { Text(it) } },
        isError = problem != null,
        keyboardOptions = asTyped(keyboard, enter),
        keyboardActions = KeyboardActions { onEnter() },
        singleLine = true,
        shape = MaterialTheme.shapes.small,
        colors = fieldColors(),
    )
}

@Composable
fun Field(
    label: String,
    value: TextFieldValue,
    onType: (TextFieldValue) -> Unit,
    modifier: Modifier = Modifier,
    example: String? = null,
    style: TextStyle = Words.bodyLarge,
    enter: ImeAction = ImeAction.Done,
    onEnter: () -> Unit = {},
) {
    OutlinedTextField(
        value = value,
        onValueChange = onType,
        modifier = modifier.fillMaxWidth(),
        textStyle = style,
        label = { Text(label, maxLines = 1, overflow = TextOverflow.Ellipsis) },
        placeholder = example?.let { { Text(it, style = style, maxLines = 1, overflow = TextOverflow.Ellipsis) } },
        keyboardOptions = asTyped(KeyboardType.Text, enter),
        keyboardActions = KeyboardActions { onEnter() },
        singleLine = true,
        shape = MaterialTheme.shapes.small,
        colors = fieldColors(),
    )
}

private fun asTyped(keyboard: KeyboardType, enter: ImeAction) =
    KeyboardOptions(KeyboardCapitalization.None, autoCorrectEnabled = false, keyboard, enter)

@Composable
private fun fieldColors(): TextFieldColors {
    val paint = LocalPaint.current

    return OutlinedTextFieldDefaults.colors(
        unfocusedBorderColor = paint.border,
        unfocusedPlaceholderColor = paint.muted,
        focusedPlaceholderColor = paint.muted,
    )
}
