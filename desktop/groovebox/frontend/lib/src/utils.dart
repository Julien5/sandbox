import 'dart:io';

const String _unknownDevice = 'Unknown MIDI Device';

const String _androidGenericDevice = 'USB MIDI Device';

final RegExp _alsaInterfaceTerm = RegExp(
  r'\bPort[-_]?\d*\b',
  caseSensitive: false,
);

final RegExp _androidInterfaceTerm = RegExp(
  r'\b(Port|Input|Output|Device)[-_]?\d*\b',
  caseSensitive: false,
);

final RegExp _bracketed = RegExp(r'\[.*?\]');

String _stripInterfaceTerms(String input, RegExp interfaceTerm) {
  return input
      .replaceAll(RegExp(r'\bMIDI\b', caseSensitive: false), 'MIDI')
      .replaceAll(interfaceTerm, '')
      .replaceAll(RegExp(r'\s+'), ' ')
      .trim();
}

String formatMidiPortNameAlsa(String rawName) {
  if (rawName.trim().isEmpty) return _unknownDevice;

  String cleaned = rawName;

  cleaned = cleaned.replaceAll(RegExp(r'\s+\d+:\d+$'), '');

  if (cleaned.contains(':')) {
    final parts = cleaned.split(':');
    final client = parts[0].trim();
    final port = parts.sublist(1).join(':').trim();

    if (port.toLowerCase().startsWith(client.toLowerCase())) {
      final remainder = port.substring(client.length).trim();
      cleaned = remainder.isEmpty ? client : '$client $remainder';
    } else {
      cleaned = '$client $port';
    }
  }

  cleaned = _stripInterfaceTerms(cleaned, _alsaInterfaceTerm);

  if (cleaned.isEmpty && rawName.contains(':')) {
    cleaned = rawName.split(':')[0].trim();
  }

  return cleaned;
}

String formatMidiPortNameAndroid(String rawName) {
  if (rawName.trim().isEmpty) return _unknownDevice;

  String cleaned = rawName;

  final nameAttrMatch = RegExp(
    r'name=([^,\s\]]+)',
    caseSensitive: false,
  ).firstMatch(cleaned);
  if (nameAttrMatch != null && nameAttrMatch.group(1) != null) {
    cleaned = nameAttrMatch.group(1)!;
  }

  if (cleaned.contains('product=')) {
    final productMatch = RegExp(r'product=([^,\]]+)').firstMatch(cleaned);
    if (productMatch != null) {
      cleaned = productMatch.group(1)!;
    }
  }

  cleaned = cleaned
      .replaceAll(
        RegExp(r'^UsbMidiDevice\s*(\[.*\])?', caseSensitive: false),
        '',
      )
      .replaceAll(
        RegExp(r'^Bluetooth\s*MIDI\s*Device\s*[-–]?\s*', caseSensitive: false),
        '',
      )
      .replaceAll(_bracketed, '');

  if (RegExp(
    r'^Android\s*USB\s*Peripheral$',
    caseSensitive: false,
  ).hasMatch(cleaned.trim())) {
    return _androidGenericDevice;
  }

  cleaned = _stripInterfaceTerms(cleaned, _androidInterfaceTerm);

  return cleaned.isEmpty ? _androidGenericDevice : cleaned;
}

String formatMidiPortName(String rawName) {
  String ret = rawName;
  if (Platform.isLinux) {
    ret = formatMidiPortNameAlsa(rawName);
  } else if (Platform.isAndroid) {
    ret = formatMidiPortNameAndroid(rawName);
  }
  return ret;
}
