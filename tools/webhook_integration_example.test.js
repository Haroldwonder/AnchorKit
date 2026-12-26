const {
  WEBHOOK_PAYLOAD_ALLOWLIST,
  sanitizeWebhookPayload,
} = require('./webhook_integration_example');

describe('sanitizeWebhookPayload (#1760)', () => {
  test('returns empty object for non-object or array inputs', () => {
    expect(sanitizeWebhookPayload(null)).toEqual({});
    expect(sanitizeWebhookPayload(undefined)).toEqual({});
    expect(sanitizeWebhookPayload('raw-string')).toEqual({});
    expect(sanitizeWebhookPayload(['a', 'b'])).toEqual({});
  });

  test('keeps only allowlisted fields and strips unknown/sensitive fields', () => {
    const input = {
      id: 'evt_123',
      status: 'completed',
      network: 'testnet',
      fee: '0.01',
      message: 'Settlement complete',
      secret: 'should-be-stripped',
      apiKey: 'secret-key',
      __proto__: { polluted: true },
    };

    const sanitized = sanitizeWebhookPayload(input);
    expect(sanitized).toEqual({
      id: 'evt_123',
      status: 'completed',
      network: 'testnet',
      fee: '0.01',
      message: 'Settlement complete',
    });
    expect(sanitized.secret).toBeUndefined();
    expect(sanitized.apiKey).toBeUndefined();
    expect(WEBHOOK_PAYLOAD_ALLOWLIST.has('network')).toBe(true);
  });
});
