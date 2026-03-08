import { mount } from 'svelte';
import { QueryClient } from '@tanstack/svelte-query';

import App from './App.svelte';
import './app.css';

const queryClient = new QueryClient({
  defaultOptions: {
    queries: {
      refetchOnWindowFocus: false,
      retry: 1,
      staleTime: 15_000,
    },
  },
});

const app = mount(App, {
  target: document.getElementById('app')!,
  props: {
    queryClient,
  },
});

export default app;
