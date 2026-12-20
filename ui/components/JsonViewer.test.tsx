import React from 'react';
import { render, screen } from '@testing-library/react';
import { JsonViewer } from './JsonViewer';

describe('JsonViewer', () => {
  describe('Circular Reference Detection', () => {
    it('renders [Circular] for circular object references', () => {
      const obj: any = { name: 'test' };
      obj.self = obj;

      render(<JsonViewer data={obj} />);

      expect(screen.getAllByText(/"test"/).length).toBeGreaterThan(0);
      expect(screen.getAllByText(/\[Circular\]/).length).toBeGreaterThan(0);
    });

    it('renders [Circular] for nested circular references', () => {
      const parent: any = { name: 'parent' };
      const child: any = { name: 'child', parent };
      parent.child = child;

      render(<JsonViewer data={parent} />);

      expect(screen.getAllByText(/"parent"/).length).toBeGreaterThan(0);
      expect(screen.getAllByText(/"child"/).length).toBeGreaterThan(0);
      expect(screen.getAllByText(/\[Circular\]/).length).toBeGreaterThan(0);
    });

    it('renders [Circular] for array circular references', () => {
      const arr: any[] = [1, 2, 3];
      arr.push(arr);

      render(<JsonViewer data={arr} />);

      expect(screen.getAllByText(/^1$/).length).toBeGreaterThan(0);
      expect(screen.getAllByText(/\[Circular\]/).length).toBeGreaterThan(0);
    });

    it('handles deeply nested circular references', () => {
      const root: any = { level: 0 };
      let current = root;
      for (let i = 1; i < 5; i++) {
        current.next = { level: i };
        current = current.next;
      }
      current.next = root;

      render(<JsonViewer data={root} defaultExpandDepth={10} />);

      expect(screen.getAllByText(/"level"/).length).toBeGreaterThan(0);
      expect(screen.getAllByText(/\[Circular\]/).length).toBeGreaterThan(0);
    });

    it('handles multiple circular references in same object', () => {
      const obj: any = { name: 'root' };
      const child1: any = { name: 'child1' };
      const child2: any = { name: 'child2' };

      obj.child1 = child1;
      obj.child2 = child2;
      child1.parent = obj;
      child2.parent = obj;
      child1.sibling = child2;
      child2.sibling = child1;

      render(<JsonViewer data={obj} />);

      expect(screen.getAllByText(/"root"/).length).toBeGreaterThan(0);
      expect(screen.getAllByText(/"child1"/).length).toBeGreaterThan(0);
      expect(screen.getAllByText(/"child2"/).length).toBeGreaterThan(0);
      expect(screen.getAllByText(/\[Circular\]/).length).toBeGreaterThan(0);
    });

    it('preserves non-circular data correctly', () => {
      const data = {
        user: {
          name: 'John Doe',
          age: 30,
          address: {
            street: '123 Main St',
            city: 'Springfield',
          },
        },
        items: [1, 2, 3],
      };

      render(<JsonViewer data={data} />);

      expect(screen.getAllByText(/"John Doe"/).length).toBeGreaterThan(0);
      expect(screen.getAllByText(/30/).length).toBeGreaterThan(0);
      expect(screen.getAllByText(/"123 Main St"/).length).toBeGreaterThan(0);
      expect(screen.getAllByText(/"Springfield"/).length).toBeGreaterThan(0);
      expect(screen.queryByText(/\[Circular\]/)).not.toBeInTheDocument();
    });
  });

  describe('Basic Rendering', () => {
    it('renders simple JSON data with a title', () => {
      render(<JsonViewer data={{ key: 'value', ok: true }} title="Response" />);

      expect(screen.getByText('Response')).toBeInTheDocument();
      expect(screen.getAllByText(/"key"/).length).toBeGreaterThan(0);
      expect(screen.getAllByText(/"value"/).length).toBeGreaterThan(0);
      expect(screen.getAllByText('true').length).toBeGreaterThan(0);
    });
  });
});
