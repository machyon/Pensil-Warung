import 'api_exception.dart';

/// English text per API error `code` (`docs/api.md`). Codes missing here fall back to the server's message.
const _en = {
  'invalid_body': 'The request is not valid.',
  'invalid_query': 'The request parameters are not valid.',
  'invalid_path': 'The request address is not valid.',
  'invalid_value': 'The value you entered is not valid.',
  'invalid_name': 'The name you entered is not valid.',
  'invalid_quantity': 'The quantity you entered is not valid.',
  'invalid_price': 'The price you entered is not valid.',
  'product_not_found': 'Product not found.',
  'lines_invalid': 'Some lines are not valid.',
  'not_found': 'Data not found.',
  'unauthorized': 'Your session has ended. Please log in again.',
  'invalid_credentials': 'Wrong email or password.',
  'forbidden': 'You do not have access to do this.',
  'account_gone': 'Account not found. Please log in again.',
  'email_taken': 'This email is already in use.',
  'username_taken': 'This username is already in use.',
  'name_taken': 'This product name is already in use.',
  'email_registered': 'This email is already registered. Please log in with your password.',
  'google_account': 'This account signs in with Google, so it cannot be changed here.',
  'reauth_required': 'Please verify your account again to continue.',
  'stock_insufficient': 'Not enough stock.',
  'nothing_to_update': 'Nothing was changed.',
  'already_voided': 'This transaction was already cancelled.',
  'item_not_found': 'Item not found in this transaction.',
  'no_changes': 'No changes.',
  'not_editable': 'This cannot be changed.',
  'time_passed': 'The time for this action has passed.',
  'payload_too_large': 'The file is too large.',
  'unsupported_image': 'The photo must be a JPEG, PNG or WebP.',
  'storage_unavailable': 'Photo storage is unavailable. Try again later.',
  'db_unavailable': 'The server is busy. Try again in a moment.',
  'internal': 'Something went wrong on our side. Try again.',
};

/// English text for an error [code], or [fallback] (the server's message) when the code is unmapped.
String errorCodeText(String? code, String fallback) => _en[code] ?? fallback;

/// The text to show for a failed call. Indonesian is the server's own message; English is
/// mapped by `code`. A network failure has no code, so it has a line in both languages.
String errorText(Object e, {required bool en}) {
  if (e is ApiException) {
    if (!en) return e.message;
    // Two codes carry a second message (see docs/api.md), told apart by the Indonesian text.
    if (e.code == 'invalid_credentials' && e.message.contains('saat ini')) return 'Current password is wrong.';
    if (e.code == 'unauthorized' && e.message.contains('Google')) return 'Invalid Google token.';
    return errorCodeText(e.code, e.message);
  }
  return en ? 'No connection. Try again.' : 'Tidak ada koneksi. Coba lagi.';
}
