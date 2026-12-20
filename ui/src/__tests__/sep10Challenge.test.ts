/**
 * Tests for SEP-10 challenge verification.
 *
 * The Stellar SDK XDR layer is mocked with lightweight in-memory fixtures so the
 * tests exercise only the validation logic in sep10Challenge.ts.
 */

const mockRegistry: Record<string, unknown> = {};

jest.mock(
  '@stellar/stellar-sdk',
  () => ({
    xdr: {
      TransactionEnvelope: {
        fromXDR: (value: string) => {
          if (!(value in mockRegistry)) throw new Error('bad xdr');
          return mockRegistry[value];
        },
      },
    },
    StrKey: { encodeEd25519PublicKey: (key: string) => key },
    Networks: { TESTNET: 'Test SDF Network ; September 2015' },
  }),
  { virtual: true },
);

import { verifyChallenge, createChallengeVerifier } from '../sep10Challenge';

const SERVER_KEY = 'GSERVERKEY';
const HOME_DOMAIN = 'anchor.example.com';
const WEB_AUTH_DOMAIN = 'auth.anchor.example.com';
const OPTIONS = {
  serverSigningKey: SERVER_KEY,
  homeDomain: HOME_DOMAIN,
  webAuthDomain: WEB_AUTH_DOMAIN,
};

type FakeOp = { type: string; name?: string; value?: string };

const manageData = (name: string, value = 'x'): FakeOp => ({ type: 'manageData', name, value });

interface ChallengeSpec {
  source?: string;
  sequence?: string;
  ops?: FakeOp[];
  timeBounds?: { min: number; max: number } | null;
}

let counter = 0;
const nowSec = () => Math.floor(Date.now() / 1000);

function buildChallenge(spec: ChallengeSpec = {}): string {
  const {
    source = SERVER_KEY,
    sequence = '0',
    ops = [manageData(`${HOME_DOMAIN} auth`), manageData('web_auth_domain', WEB_AUTH_DOMAIN)],
    timeBounds = { min: nowSec() - 10, max: nowSec() + 290 },
  } = spec;

  const operations = ops.map((op) => ({
    body: () => ({
      switch: () => ({ name: op.type }),
      manageDataOp: () =>
        op.type === 'manageData'
          ? { dataName: Buffer.from(op.name ?? ''), dataValue: Buffer.from(op.value ?? '') }
          : undefined,
    }),
  }));

  const tx = {
    sourceAccountEd25519: () => source,
    seqNum: () => ({ toString: () => sequence }),
    operations: () => operations,
    timeBounds: () =>
      timeBounds
        ? {
            minTime: () => ({ toString: () => String(timeBounds.min) }),
            maxTime: () => ({ toString: () => String(timeBounds.max) }),
          }
        : undefined,
  };

  const key = `challenge-${counter++}`;
  mockRegistry[key] = { v1: () => ({ tx: () => tx }) };
  return key;
}

describe('verifyChallenge', () => {
  it('accepts a valid challenge', () => {
    const result = verifyChallenge(buildChallenge(), OPTIONS);
    expect(result.valid).toBe(true);
    expect(result.error).toBeUndefined();
    expect(result.details?.sourceAccount).toBe(SERVER_KEY);
    expect(result.details?.operations).toHaveLength(2);
  });

  it('accepts a challenge with only the home domain operation', () => {
    const challenge = buildChallenge({ ops: [manageData(`${HOME_DOMAIN} auth`)] });
    expect(verifyChallenge(challenge, OPTIONS).valid).toBe(true);
  });

  it('rejects malformed XDR', () => {
    const result = verifyChallenge('not-xdr', OPTIONS);
    expect(result.valid).toBe(false);
    expect(result.error).toMatch(/Failed to parse challenge XDR/);
  });

  it('rejects a wrong server signing key', () => {
    const result = verifyChallenge(buildChallenge({ source: 'GATTACKER' }), OPTIONS);
    expect(result.valid).toBe(false);
    expect(result.error).toMatch(/Source account mismatch/);
  });

  it('rejects a wrong home domain', () => {
    const challenge = buildChallenge({ ops: [manageData('evil.example.com auth')] });
    const result = verifyChallenge(challenge, OPTIONS);
    expect(result.valid).toBe(false);
    expect(result.error).toMatch(/manage_data name mismatch/);
  });

  it('rejects a wrong web_auth_domain', () => {
    const challenge = buildChallenge({
      ops: [manageData(`${HOME_DOMAIN} auth`), manageData('web_auth_domain', 'evil.example.com')],
    });
    const result = verifyChallenge(challenge, OPTIONS);
    expect(result.valid).toBe(false);
    expect(result.error).toMatch(/web_auth_domain mismatch/);
  });

  it('rejects a missing web_auth_domain when extra operations exist', () => {
    const challenge = buildChallenge({
      ops: [manageData(`${HOME_DOMAIN} auth`), manageData('something_else')],
    });
    const result = verifyChallenge(challenge, OPTIONS);
    expect(result.valid).toBe(false);
    expect(result.error).toMatch(/Missing web_auth_domain/);
  });

  it('rejects a non-zero sequence unless explicitly allowed', () => {
    const challenge = buildChallenge({ sequence: '42' });
    const result = verifyChallenge(challenge, OPTIONS);
    expect(result.valid).toBe(false);
    expect(result.error).toMatch(/Invalid sequence number/);
    expect(verifyChallenge(challenge, { ...OPTIONS, allowNonZeroSequence: true }).valid).toBe(true);
  });

  it('rejects expired time bounds', () => {
    const challenge = buildChallenge({ timeBounds: { min: nowSec() - 2000, max: nowSec() - 1000 } });
    const result = verifyChallenge(challenge, OPTIONS);
    expect(result.valid).toBe(false);
    expect(result.error).toMatch(/expired/);
  });

  it('rejects time bounds that are not yet valid', () => {
    const challenge = buildChallenge({ timeBounds: { min: nowSec() + 1000, max: nowSec() + 2000 } });
    const result = verifyChallenge(challenge, OPTIONS);
    expect(result.valid).toBe(false);
    expect(result.error).toMatch(/not yet valid/);
  });

  it('rejects inverted time bounds', () => {
    const challenge = buildChallenge({ timeBounds: { min: nowSec() + 100, max: nowSec() - 100 } });
    const result = verifyChallenge(challenge, OPTIONS);
    expect(result.valid).toBe(false);
    expect(result.error).toMatch(/Invalid time bounds/);
  });

  it('rejects missing time bounds', () => {
    const result = verifyChallenge(buildChallenge({ timeBounds: null }), OPTIONS);
    expect(result.valid).toBe(false);
    expect(result.error).toMatch(/missing time bounds/);
  });

  it('rejects a challenge with no operations', () => {
    const result = verifyChallenge(buildChallenge({ ops: [] }), OPTIONS);
    expect(result.valid).toBe(false);
    expect(result.error).toMatch(/no operations/);
  });

  it('rejects a non-manage_data first operation', () => {
    const result = verifyChallenge(buildChallenge({ ops: [{ type: 'payment' }] }), OPTIONS);
    expect(result.valid).toBe(false);
    expect(result.error).toMatch(/First operation must be manage_data/);
  });

  it('rejects extra non-manage_data operations', () => {
    const challenge = buildChallenge({
      ops: [
        manageData(`${HOME_DOMAIN} auth`),
        manageData('web_auth_domain', WEB_AUTH_DOMAIN),
        { type: 'payment' },
      ],
    });
    const result = verifyChallenge(challenge, OPTIONS);
    expect(result.valid).toBe(false);
    expect(result.error).toMatch(/Unexpected operation type: payment/);
  });

  it('returns a failure result instead of throwing on unexpected structures', () => {
    mockRegistry['broken'] = {
      v1: () => {
        throw new Error('not a v1 envelope');
      },
    };
    const result = verifyChallenge('broken', OPTIONS);
    expect(result.valid).toBe(false);
    expect(result.error).toMatch(/Verification failed/);
  });
});

describe('createChallengeVerifier', () => {
  it('returns a verifier bound to the given options', () => {
    const verify = createChallengeVerifier(OPTIONS);
    expect(verify(buildChallenge()).valid).toBe(true);
    expect(verify(buildChallenge({ source: 'GATTACKER' })).valid).toBe(false);
  });
});
