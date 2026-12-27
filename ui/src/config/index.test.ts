import { configSchema } from './schema';

const validConfig = {
  NODE_ENV: 'test',
  PORT: '3000',
  DATABASE_URL: 'https://database.example.com',
  STELLAR_RPC_URL: 'https://rpc.example.com',
  HORIZON_URL: 'https://horizon.example.com',
  ANCHOR_API_KEY: 'anchor-api-key',
  ADMIN_SECRET_KEY: 'admin-secret-key',
};

const requiredFields = [
  'NODE_ENV',
  'PORT',
  'STELLAR_RPC_URL',
  'HORIZON_URL',
  'ANCHOR_API_KEY',
] as const;
const backendOnlyFields = ['DATABASE_URL', 'ADMIN_SECRET_KEY'] as const;

describe('configSchema', () => {
  it('defines required configuration fields', () => {
    for (const field of requiredFields) {
      expect(configSchema.safeParse({ ...validConfig, [field]: undefined }).success).toBe(false);
    }
  });

  it('requires the backend-only DATABASE_URL', () => {
    expect(configSchema.safeParse({ ...validConfig, DATABASE_URL: undefined }).success).toBe(false);
  });

  it('requires the backend-only ADMIN_SECRET_KEY', () => {
    expect(configSchema.safeParse({ ...validConfig, ADMIN_SECRET_KEY: undefined }).success).toBe(false);
  });

  it.each(['development', 'production', 'test'])(
    'requires NODE_ENV to be one of development, production, or test (%s)',
    (NODE_ENV) => {
      expect(configSchema.safeParse({ ...validConfig, NODE_ENV }).success).toBe(true);
    },
  );

  it('rejects an invalid NODE_ENV', () => {
    expect(configSchema.safeParse({ ...validConfig, NODE_ENV: 'staging' }).success).toBe(false);
  });

  it('validates that browser imports only need frontend configuration', () => {
    const backendFields = [
      ...requiredFields.filter((field) => field !== 'NODE_ENV'),
      ...backendOnlyFields,
    ];
    const previousValues = new Map(
      backendFields.map((field) => [field, process.env[field]]),
    );
    const exitSpy = jest.spyOn(process, 'exit').mockImplementation(() => {
      throw new Error('process.exit should not be called when importing the browser entry point');
    });

    try {
      for (const field of backendFields) {
        delete process.env[field];
      }

      jest.isolateModules(() => {
        const browserEntry = require('../index');
        expect(browserEntry.loadConfig).toEqual(expect.any(Function));
      });
      expect(exitSpy).not.toHaveBeenCalled();
    } finally {
      for (const [field, value] of previousValues) {
        if (value === undefined) {
          delete process.env[field];
        } else {
          process.env[field] = value;
        }
      }
      exitSpy.mockRestore();
    }
  });
});
