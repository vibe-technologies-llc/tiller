package tiller.phone.part

import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.text.KeyboardOptions
import androidx.compose.foundation.text.input.TextFieldState
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.OutlinedSecureTextField
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.remember
import androidx.compose.runtime.rememberUpdatedState
import androidx.compose.runtime.getValue
import androidx.compose.runtime.snapshotFlow
import androidx.compose.ui.Modifier
import androidx.compose.ui.text.input.ImeAction
import androidx.compose.ui.text.input.KeyboardType
import kotlinx.coroutines.flow.drop

@Composable
fun SecretField(
    label: String,
    held: String,
    onType: (String) -> Unit,
    modifier: Modifier = Modifier,
    problem: String? = null,
    example: String? = null,
) {
    val state = remember { TextFieldState(held) }
    val told by rememberUpdatedState(onType)

    LaunchedEffect(state) { snapshotFlow { state.text.toString() }.drop(1).collect { told(it) } }

    OutlinedSecureTextField(
        state = state,
        modifier = modifier.fillMaxWidth(),
        label = { Text(label) },
        placeholder = example?.let { { Text(it) } },
        supportingText = problem?.let { { Text(it) } },
        isError = problem != null,
        keyboardOptions = KeyboardOptions(autoCorrectEnabled = false, keyboardType = KeyboardType.Password, imeAction = ImeAction.Done),
        shape = MaterialTheme.shapes.small,
    )
}
