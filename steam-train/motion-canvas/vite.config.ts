import motionCanvas from '@motion-canvas/vite-plugin';
import {defineConfig} from 'vite';

export default defineConfig({
  plugins: [
    motionCanvas({
      project: './src/project.ts',
      // The plugin resolves this against the working directory, not this file.
      output: './out/frames',
    }),
  ],
  server: {
    // ../shared holds the scene spec; Vite refuses files outside its root otherwise.
    fs: {allow: ['..']},
    // Frames are written here mid-render and must not trigger the file watcher.
    watch: {ignored: ['**/out/**']},
  },
});
