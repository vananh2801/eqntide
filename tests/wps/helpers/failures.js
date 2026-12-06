// Inject host failures before, instead of, or after an observable mutation.
function failurePlan() {
  const pending = new Map();
  const calls = [];
  return {
    calls,
    failNext(operation, behavior = 'before') {
      const queue = pending.get(operation) || [];
      queue.push(behavior);
      pending.set(operation, queue);
    },
    run(operation, mutate) {
      calls.push(operation);
      const behavior = pending.get(operation)?.shift();
      if (behavior === 'before') throw Error(`${operation} failed before mutation`);
      if (behavior === 'noop') return undefined;
      const result = mutate();
      if (behavior === 'after') throw Error(`${operation} failed after mutation`);
      return result;
    }
  };
}

module.exports = { failurePlan };
